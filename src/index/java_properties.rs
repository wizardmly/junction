//! The Kotlin uses of a Java getter or setter as a property: `label.text`
//! for `getText()`, `label.text = …` for `setText(…)`.

use super::symbols::NodeAt;
use std::collections::HashMap;
use std::ops::Range;
use std::path::Path;

use tree_sitter::Node;

use super::lang::Lang;
use super::nav::{self, Target, Usage, owned_by, with_supers};
use super::store::ProjectIndex;
use super::symbols;
use crate::domain::java_in_kotlin;
use crate::domain::rename::{Occurrence, offset_of, quoted};

/// The properties the Java method `method` may be an accessor of in Kotlin.
fn properties(method: &str) -> Vec<String> {
    match method.strip_prefix("set").filter(|rest| !rest.is_empty()) {
        Some(rest) => [format!("get{rest}"), format!("is{rest}")].iter().filter_map(|getter| java_in_kotlin::property(getter)).collect(),
        None => java_in_kotlin::property(method).into_iter().collect(),
    }
}

/// Where Kotlin code uses the Java method `method`, declared at `line` of
/// `path`, as a property. `open` are the editors' texts, by path.
pub fn usages(index: &ProjectIndex, root: &Path, path: &str, line: u32, method: &str, open: &HashMap<String, String>) -> Vec<Usage> {
    let declared = index.file(path).filter(|e| e.lang == Lang::Java).and_then(|e| e.symbols.iter().find(|s| s.line == line && s.name == method && s.kind.is_callable()));
    let Some(class) = declared.and_then(|s| s.container.clone()) else { return Vec::new() };
    let mut texts: HashMap<String, Option<String>> = HashMap::new();
    let related = |t: &Target| {
        let Some(other) = &t.container else { return false };
        // What overrides it, or what it overrides.
        let below = |ty: &str, above: &str| with_supers(index, ty.to_owned()).iter().any(|ty| owned_by(Some(above), ty));
        t.name == method && (t.path == path && t.line == line || below(other, &class) || below(&class, other))
    };
    let mut out = Vec::new();
    // `isDirty`: its calls are found by its name.
    for name in properties(method).iter().filter(|name| *name != method) {
        for usage in nav::usages_with(index, root, name, Some(Lang::Kotlin), open) {
            if index.file(&usage.path).is_none_or(|e| e.lang != Lang::Kotlin) {
                continue;
            }
            let text = texts.entry(usage.path.clone()).or_insert_with(|| open.get(&usage.path).cloned().or_else(|| index.read_text(&usage.path)));
            let Some(text) = text.as_deref() else { continue };
            let Some(at) = offset_of(text, usage.line, usage.col).filter(|at| text[*at..].starts_with(name.as_str())) else { continue };
            if text[at + name.len()..].trim_start().starts_with('(') {
                continue;
            }
            if nav::definitions(index, &usage.path, Lang::Kotlin, text, at).iter().any(related) {
                out.push(usage);
            }
        }
    }
    out
}

/// The property uses a Rename of the accessor `method` rewrites: its own,
/// and for a getter the writes its setter has, which name the property too.
pub fn renamed_usages(index: &ProjectIndex, root: &Path, path: &str, line: u32, method: &str, open: &HashMap<String, String>) -> Vec<Usage> {
    let mut out = usages(index, root, path, line, method, open);
    if method.starts_with("set") {
        return out;
    }
    let Some(entry) = index.file(path) else { return out };
    let class = entry.symbols.iter().find(|s| s.line == line && s.name == method).and_then(|s| s.container.clone());
    let setter = java_in_kotlin::setter(method);
    for other in entry.symbols.iter().filter(|s| s.name == setter && s.kind.is_callable() && s.container == class) {
        for usage in usages(index, root, path, other.line, &setter, open) {
            if !out.iter().any(|u| (&u.path, u.line, u.col) == (&usage.path, usage.line, usage.col)) {
                out.push(usage);
            }
        }
    }
    out
}

/// Whether the method `name` is a getter or setter of the property
/// `property`.
fn is_accessor(name: &str, property: &str) -> bool {
    java_in_kotlin::getters(property).iter().any(|g| g == name || java_in_kotlin::setter(g) == name)
}

/// What a Rename of the property `word`, used in Kotlin text up to `end`,
/// renames when a Java getter and setter make it (one of them declared at
/// `line` of `declaration`): the methods, their uses and the property's, as
/// IntelliJ's `RenameJavaSyntheticPropertyHandler`. None for any other name.
pub fn property_occurrences(index: &ProjectIndex, root: &Path, declaration: &str, line: u32, word: &str, text: &str, end: usize) -> Option<Vec<Occurrence>> {
    if text[end..].trim_start().starts_with('(') {
        return None;
    }
    let entry = index.file(declaration).filter(|e| e.lang == Lang::Java)?;
    let found = entry.symbols.iter().find(|s| s.line == line && s.kind.is_callable() && is_accessor(&s.name, word))?;
    let accessors: Vec<_> = entry.symbols.iter().filter(|s| s.kind.is_callable() && s.container == found.container && is_accessor(&s.name, word)).collect();
    let mut out: Vec<Occurrence> = Vec::new();
    for accessor in &accessors {
        let mut hits = nav::rename_hits(index, root, &accessor.name);
        nav::mark_other_symbols(index, root, declaration, accessor.line, &accessor.name, &mut hits);
        out.extend(hits.into_iter().filter(|o| o.code && o.other.is_none()));
    }
    // A getter's include what the setter's writes have.
    let getter = accessors.iter().find(|s| !s.name.starts_with("set")).or(accessors.first())?;
    let uses = renamed_usages(index, root, declaration, getter.line, &getter.name, &HashMap::new());
    out.extend(uses.into_iter().map(|u| Occurrence { path: u.path, line: u.line, col: u.col, text: u.text, code: true, other: None }));
    out.sort_by(|a, b| (&a.path, a.line, a.col).cmp(&(&b.path, b.line, b.col)));
    out.dedup_by(|a, b| (&a.path, a.line, a.col) == (&b.path, b.line, b.col));
    Some(out)
}

/// A property rename's edits at the occurrences `at` of one file: the
/// property `old` becomes `new`, its getter and setter theirs.
pub fn property_edits(text: &str, kotlin: bool, at: &[usize], old: &str, new: &str) -> Vec<(Range<usize>, String)> {
    let is = new.strip_prefix("is").filter(|rest| rest.starts_with(|c: char| c.is_uppercase()));
    let getter = is.map_or_else(|| format!("get{}", capitalized(new)), |_| new.to_owned());
    let setter = format!("set{}", is.map_or_else(|| capitalized(new), str::to_owned));
    let mut out = Vec::new();
    for &at in at {
        let length = text[at..].find(|c: char| !(c.is_alphanumeric() || c == '_')).unwrap_or(text.len() - at);
        let word = &text[at..at + length];
        let called = !kotlin || text[at + length..].trim_start().starts_with('(');
        let renamed = if kotlin && word == old && !called {
            quoted(new)
        } else if java_in_kotlin::getters(old).iter().any(|g| g == word) {
            getter.clone()
        } else if is_accessor(word, old) {
            setter.clone()
        } else {
            continue;
        };
        out.push((at..at + length, renamed));
    }
    out
}

fn capitalized(name: &str) -> String {
    let mut chars = name.chars();
    chars.next().map(|c| c.to_uppercase().chain(chars).collect()).unwrap_or_default()
}

/// The first node from `node` up of one of the `kinds`, not past a statement.
fn up<'a>(node: Node<'a>, kinds: &[&str]) -> Option<Node<'a>> {
    std::iter::successors(Some(node), |n| n.parent()).take(4).find(|n| kinds.contains(&n.kind()))
}

/// Whether `value` needs parentheses after `op` (`-`, `+`, …) in a binary
/// expression.
fn parenthesized(value: Node, op: &str) -> bool {
    match value.kind() {
        "additive_expression" => op != "+",
        "multiplicative_expression" => !matches!(op, "+" | "-"),
        kind => matches!(kind, "comparison_expression" | "equality_expression" | "conjunction_expression" | "disjunction_expression" | "elvis_expression" | "infix_expression" | "range_expression" | "if_expression" | "when_expression"),
    }
}

/// What a Kotlin file's uses at `at` of the property behind the accessor
/// `old` become when it is renamed `new`, as IntelliJ's
/// `renameJavaPropertyAccess`: the new property while the two accessors
/// still make one; else a read is the property of the new getter or its
/// call, and a write the setter's call.
pub fn rewrites(text: &str, at: &[usize], old: &str, new: &str) -> Vec<(Range<usize>, String)> {
    let Some(tree) = symbols::parse(Lang::Kotlin, text) else { return Vec::new() };
    let mut out = Vec::new();
    for &at in at {
        let length = text[at..].find(|c: char| !(c.is_alphanumeric() || c == '_')).unwrap_or(text.len() - at);
        let property = &text[at..at + length];
        let (getter, setter) = match old.strip_prefix("set") {
            Some(_) => {
                let is = property.strip_prefix("is").is_some_and(|rest| rest.starts_with(|c: char| c.is_uppercase()));
                (if is { property.to_owned() } else { format!("get{}", capitalized(property)) }, new.to_owned())
            }
            None => (new.to_owned(), java_in_kotlin::setter(old)),
        };
        let renamed = java_in_kotlin::property(&getter);
        let name = at..at + length;
        if let Some(renamed) = renamed.as_ref().filter(|_| java_in_kotlin::setter(&getter) == setter) {
            out.push((name, renamed.clone()));
            continue;
        }
        let Some(node) = tree.root_node().node_at(at, at + length) else { continue };
        // The assignment or increment writing it, the property last in it.
        let target = up(node, &["directly_assignable_expression"]).filter(|t| t.end_byte() == name.end);
        let assignment = target.and_then(|t| t.parent()).filter(|p| p.kind() == "assignment");
        let step = up(node, &["postfix_expression", "prefix_expression"]).filter(|e| {
            let written = &text[e.byte_range()];
            (written.ends_with("++") || written.ends_with("--")) && written[..written.len() - 2].ends_with(property) || (written.starts_with("++") || written.starts_with("--")) && written.ends_with(property)
        });
        // How the property is read, and what is written before it: `label.`.
        let read = |receiver: &str| match &renamed {
            Some(renamed) => format!("{receiver}{renamed}"),
            None => format!("{receiver}{getter}()"),
        };
        if let Some(assignment) = assignment {
            let mut cursor = assignment.walk();
            let children: Vec<Node> = assignment.children(&mut cursor).filter(|c| !c.kind().ends_with("comment")).collect();
            let [left, operator, value] = children[..] else { continue };
            let operator = &text[operator.byte_range()];
            let mut before = format!("{setter}(");
            let mut after = ")".to_owned();
            if let Some(op) = operator.strip_suffix('=').filter(|op| !op.is_empty()) {
                before.push_str(&format!("{} {op} ", read(&text[left.start_byte()..at])));
                if parenthesized(value, op) {
                    before.push('(');
                    after.push(')');
                }
            }
            out.push((at..value.start_byte(), before));
            out.push((value.end_byte()..value.end_byte(), after));
        } else if let Some(step) = step {
            // Its value used (`a[i++]`), there is no call to write it as.
            if !step.parent().is_some_and(|p| matches!(p.kind(), "statements" | "control_structure_body" | "source_file")) {
                continue;
            }
            let written = &text[step.byte_range()];
            let by = if written.contains("++") { "inc" } else { "dec" };
            let start = if written.starts_with("++") || written.starts_with("--") { step.start_byte() + 2 } else { step.start_byte() };
            let receiver = &text[start..at];
            out.push((step.byte_range(), format!("{receiver}{setter}({}.{by}())", read(receiver))));
        } else if renamed.is_some() {
            out.push((name, renamed.clone().unwrap_or_default()));
        } else if text[..at].ends_with("::") {
            out.push((name, getter.clone()));
        } else if text[..at].ends_with('$') {
            out.push((name, format!("{{{getter}()}}")));
        } else {
            out.push((name, format!("{getter}()")));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kotlin_uses_of_java_accessors() {
        let label = "package lib;\n\npublic class Label {\n    public String getText() { return null; }\n    public void setText(String text) {}\n}\n";
        let sub = "package lib;\n\npublic class Title extends Label {\n    @Override\n    public String getText() { return null; }\n}\n";
        let other = "package lib\n\nclass Note(var text: String)\n";
        let kotlin = "package a\n\nimport lib.*\n\nfun f(l: Label, n: Note, t: Title) {\n    println(l.text)\n    l.text = n.text\n    l.text += \"a\"\n    println(t.text)\n    val text = l.getText()\n    println(text)\n}\n";
        let (dir, index) = nav::tests::project(&[("lib/Label.java", label), ("lib/Title.java", sub), ("lib/Note.kt", other), ("a/Use.kt", kotlin)]);
        let lines = |line: u32, method: &str| usages(&index, &dir, "lib/Label.java", line, method, &HashMap::new()).into_iter().map(|u| (u.line, u.col)).collect::<Vec<_>>();
        assert_eq!(lines(3, "getText"), [(5, 14), (7, 6), (8, 14)]);
        assert_eq!(lines(4, "setText"), [(6, 6), (7, 6)]);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn a_property_rename_renames_getter_and_setter() {
        let label = "package lib;\n\npublic class Label {\n    public String getText() { return null; }\n    public void setText(String text) {}\n    public boolean isDirty() { return false; }\n    public void setDirty(boolean dirty) {}\n    void f() { setText(getText()); }\n}\n";
        let kotlin = "package a\n\nimport lib.Label\n\nfun f(l: Label) {\n    l.text = l.text + l.getText()\n    l.isDirty = !l.isDirty\n    val text = 1\n}\n";
        let (dir, index) = nav::tests::project(&[("lib/Label.java", label), ("a/Use.kt", kotlin)]);
        let renamed = |word: &str, line: u32, new: &str| {
            let at = kotlin.find(&format!("l.{word}")).unwrap() + 2;
            let found = property_occurrences(&index, &dir, "lib/Label.java", line, word, kotlin, at + word.len()).unwrap();
            [("lib/Label.java", label), ("a/Use.kt", kotlin)].map(|(path, text)| {
                let at: Vec<usize> = found.iter().filter(|o| o.path == path).filter_map(|o| offset_of(text, o.line, o.col)).collect();
                let mut edits = property_edits(text, path.ends_with(".kt"), &at, word, new);
                edits.sort_by_key(|(r, _)| r.start);
                crate::domain::rename::spliced(text, &edits)
            })
        };
        let [java, use_] = renamed("text", 3, "title");
        assert_eq!(java, label.replace("Text(", "Title("));
        assert_eq!(use_, kotlin.replace("l.text", "l.title").replace("getText", "getTitle"));
        let [java, use_] = renamed("isDirty", 5, "isChanged");
        assert_eq!(java, label.replace("isDirty()", "isChanged()").replace("setDirty(boolean", "setChanged(boolean"));
        assert_eq!(use_, kotlin.replace("l.isDirty", "l.isChanged"));
        // A call by the method's name is the method's own rename.
        let at = kotlin.find("getText").unwrap();
        assert!(property_occurrences(&index, &dir, "lib/Label.java", 3, "getText", kotlin, at + 7).is_none());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn rewrites_kotlin_uses_of_a_renamed_accessor() {
        let rewritten = |text: &str, old: &str, new: &str| {
            // `^` before each use.
            let mut at = Vec::new();
            let mut plain = String::new();
            for (i, part) in text.split('^').enumerate() {
                if i > 0 {
                    at.push(plain.len());
                }
                plain.push_str(part);
            }
            let mut edits = rewrites(&plain, &at, old, new);
            edits.sort_by_key(|(r, _)| (r.start, r.end));
            for (range, new) in edits.into_iter().rev() {
                plain.replace_range(range, &new);
            }
            plain
        };
        // The property follows while the two still make one.
        assert_eq!(rewritten("fun f() {\n    l.^text = l.^text\n}\n", "getText", "getText"), "fun f() {\n    l.text = l.text\n}\n");
        assert_eq!(rewritten("fun f() {\n    println(l.^isDirty)\n}\n", "setDirty", "setDirty"), "fun f() {\n    println(l.isDirty)\n}\n");
        // A getter renamed alone: the reads have the new property, the writes
        // call the old setter.
        let text = "fun f() {\n    l.^text = l.^text\n    l.^text += \"a\"\n    l?.^count -= a - b\n    l.^count++\n    ++^count\n    println(\"$^text\")\n    x(l::^text)\n}\n";
        assert_eq!(
            rewritten(text, "getText", "getTitle"),
            "fun f() {\n    l.setText(l.title)\n    l.setText(l.title + \"a\")\n    l?.setText(l?.title - (a - b))\n    l.setText(l.title.inc())\n    setText(title.inc())\n    println(\"$title\")\n    x(l::title)\n}\n"
        );
        // To a name that is no getter's: calls.
        assert_eq!(
            rewritten("fun f() {\n    l.^text = \"a\"\n    println(l.^text + \"$^text\")\n    x(l::^text)\n}\n", "getText", "readText"),
            "fun f() {\n    l.setText(\"a\")\n    println(l.readText() + \"${readText()}\")\n    x(l::readText)\n}\n"
        );
        // A setter renamed: only what writes.
        assert_eq!(rewritten("fun f() {\n    l.^text = \"a\"\n    l.^text += \"b\"\n}\n", "setText", "assign"), "fun f() {\n    l.assign(\"a\")\n    l.assign(l.text + \"b\")\n}\n");
    }
}
