//! The members a class can override or must implement, for Override /
//! Implement Methods: its supertypes' members through the hierarchy
//! (nearest first, so a class's own override of an interface's member
//! wins), read from the project's and libraries' sources, type
//! parameters replaced by the class's arguments; then `Any` / `Object`.
//! Of several types of a name, the one in the referring file wins, then
//! one in its directory (its package), then any.

use std::collections::{HashMap, HashSet, VecDeque};
use std::ops::Range;
use std::path::Path;

use super::generate::{ClassInfo, class_at, java_members};
use super::lang::Lang;
use super::store::ProjectIndex;
use super::symbols::{self, SymbolKind};
use crate::domain::completion::Overriding;
use crate::domain::generate;
use crate::domain::imports::ImportStyle;
use crate::domain::imports;
use crate::domain::{java_in_kotlin, kotlin_in_java};
use crate::domain::overrides::{self as ov, Member, SuperType};

/// The directory part of a project path.
fn dir_of(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(d, _)| d)
}

/// (owner's simple name, member) for each member, nearest owner first;
/// `from` is the class's file.
pub fn super_members(index: &ProjectIndex, root: &Path, lang: Lang, from: &str, class_header: &str) -> Vec<(String, Member)> {
    let kotlin = lang == Lang::Kotlin;
    let family = lang.family();
    let mut sources: HashMap<String, Option<String>> = HashMap::new();
    // (supertype, its outer type arguments, the file naming it, the direct
    // supertype it's reached through when that is a Java interface).
    let mut queue: VecDeque<(SuperType, Vec<(String, String)>, String, Option<String>)> = ov::supertypes(class_header, kotlin).into_iter().map(|s| (s, Vec::new(), from.to_owned(), None)).collect();
    let direct: Vec<String> = queue.iter().map(|(s, ..)| s.name.clone()).collect();
    let mut visited = HashSet::new();
    let mut out: Vec<(String, Member)> = Vec::new();
    // Kotlin: the direct supertypes each member with a body comes from.
    let mut bodies: HashMap<String, HashSet<String>> = HashMap::new();
    let mut roots: HashMap<String, String> = direct.iter().map(|d| (d.clone(), d.clone())).collect();
    while let Some((sup, outer, referrer, through)) = queue.pop_front() {
        if !visited.insert(sup.name.clone()) || visited.len() > 64 {
            continue;
        }
        let args: Vec<String> = sup.args.iter().map(|a| ov::substitute(a, &outer)).collect();
        let rank = |path: &str| if path == referrer { 0 } else if dir_of(path) == dir_of(&referrer) { 1 } else { 2 };
        // `View.OnClickListener` is the one in `View`.
        let elsewhere = |s: &symbols::Symbol| sup.outer.as_deref().is_some_and(|outer| s.container.as_deref().and_then(|c| c.rsplit(['.', ':']).next()) != Some(outer));
        let Some((path, entry, symbol)) = index.symbols_named(&sup.name).filter(|(_, e, s)| s.kind.is_type() && family.contains(&e.lang)).min_by_key(|(p, _, s)| (elsewhere(s), rank(p))) else { continue };
        let source = sources.entry(path.to_owned()).or_insert_with(|| std::fs::read_to_string(root.join(path)).ok());
        let Some(source) = source.clone() else { continue };
        let file_header = imports::header(&source);
        let lines: Vec<&str> = source.split('\n').collect();
        let header_end = (symbol.end_line as usize).min(symbol.line as usize + 8).min(lines.len().saturating_sub(1));
        let header = lines[symbol.line as usize..=header_end].join("\n");
        let header = header.split('{').next().unwrap_or(&header).to_owned();
        let map: Vec<(String, String)> = ov::type_params(&header, &sup.name).into_iter().zip(args).collect();
        let in_interface = symbol.kind == SymbolKind::Interface || header.split_whitespace().any(|w| w == "interface");
        // A Java default method reached through a direct superinterface.
        let through = through.or_else(|| (!kotlin && in_interface && direct.contains(&sup.name)).then(|| sup.name.clone()));
        // A supertype is read in its own language, and a member of the
        // other one rewritten in the class's.
        let source_kotlin = entry.lang == Lang::Kotlin;
        for m in &entry.symbols {
            let owner = m.container.as_deref().and_then(|c| c.rsplit(['.', ':']).next());
            if owner != Some(sup.name.as_str()) || !matches!(m.kind, SymbolKind::Method | SymbolKind::Function | SymbolKind::Property) {
                continue;
            }
            let Some((member_header, has_body)) = member_header(&lines, m.line as usize, source_kotlin) else { continue };
            let Some(declared) = ov::member(&member_header, source_kotlin, in_interface, has_body) else { continue };
            // What the signature names, as the supertype's file writes it
            // (but with the class's language's types).
            let rewrite = |d: Member, annotations: &[String]| match (source_kotlin, kotlin) {
                (false, true) => vec![java_in_kotlin::override_member(d, annotations)],
                (true, false) => kotlin_in_java::override_members(&d),
                _ => vec![d],
            };
            let written: Vec<Member> = if source_kotlin == kotlin {
                ov::member(&ov::substitute(&member_header, &map), kotlin, in_interface, has_body).into_iter().collect()
            } else {
                let annotations = annotations(&lines, m.line as usize, &member_header);
                rewrite(declared.clone(), &annotations).into_iter().map(|c| substituted(c, &map)).collect()
            };
            let declared = rewrite(declared, &[]);
            for mut member in written {
                member.doc = ov::doc_comment(&lines, m.line as usize);
                member.through = through.clone();
                // The classes its signature names; type arguments come
                // from the class itself.
                if let Some(declared) = declared.iter().find(|d| d.name == member.name) {
                    member.imports = ov::type_names(declared, kotlin)
                        .into_iter()
                        .filter(|name| !map.iter().any(|(p, _)| p == name))
                        .filter_map(|name| {
                            let found = qualified_name(index, root, &mut sources, &file_header, &name, family);
                            if source_kotlin == kotlin { found } else { imported_across(&name, found, kotlin) }
                        })
                        .collect();
                }
                if kotlin && !member.is_abstract {
                    bodies.entry(ov::signature_key(&member, true)).or_default().extend(roots.get(&sup.name).cloned());
                }
                out.push((sup.name.clone(), member));
            }
        }
        for mut next in ov::supertypes(&header, source_kotlin) {
            if let Some(root) = roots.get(&sup.name).cloned() {
                roots.entry(next.name.clone()).or_insert(root);
            }
            // Its type arguments too are written for the class.
            if source_kotlin != kotlin {
                for arg in &mut next.args {
                    *arg = if kotlin { java_in_kotlin::override_type(arg, java_in_kotlin::Null::Unsaid) } else { kotlin_in_java::returned(&format!("{}?", arg.trim_end_matches('?'))) };
                }
            }
            queue.push_back((next, map.clone(), path.to_owned(), through.clone()));
        }
    }
    out.extend(ov::root_members(kotlin));
    // The nearest declaration of each member.
    let mut seen = HashSet::new();
    out.retain(|(_, m)| seen.insert(ov::signature_key(m, kotlin)));
    for (_, m) in &mut out {
        m.ambiguous = bodies.get(&ov::signature_key(m, kotlin)).is_some_and(|from| from.len() > 1);
    }
    out
}

/// The members of `class_header`'s supertypes the class read as `info`
/// doesn't declare yet: a method by its signature, a property by its name.
pub fn undeclared(index: &ProjectIndex, root: &Path, lang: Lang, from: &str, info: &ClassInfo, text: &str) -> Vec<(String, Member)> {
    let kotlin = lang == Lang::Kotlin;
    let declared = signatures(&info.method_ranges, text);
    let has = |m: &Member| match m.kind {
        ov::MemberKind::Fun => declared.iter().any(|d| ov::overrides(d, m, kotlin)),
        _ => info.methods.contains(&m.name) || info.fields.iter().any(|f| f.name == m.name),
    };
    super_members(index, root, lang, from, &info.header).into_iter().filter(|(_, m)| !has(m)).collect()
}

/// (name, parameter types, …) of each method written.
fn signatures(method_ranges: &[(String, Range<usize>)], text: &str) -> Vec<(String, Vec<String>, bool)> {
    method_ranges.iter().filter_map(|(_, r)| ov::declared_signature(&text[r.clone()])).collect()
}

/// A method a Java class body's completion writes: an override or an
/// accessor, listed as IntelliJ does (`public void onCreate`).
pub struct JavaMethod {
    pub signature: String,
    pub name: String,
    /// The parameters and `{...}`.
    pub tail: String,
    /// The class it is from; none for an accessor.
    pub owner: Option<String>,
    /// What must be implemented first, then accessors, then overrides.
    pub order: u8,
    pub overriding: Overriding,
}

/// The methods a Java class can override, and its fields' accessors, where
/// a member starts with `word` (`JavaGenerateMemberCompletionContributor`);
/// a visibility or `@Override` typed before it is replaced with the method.
pub fn java_methods(index: &ProjectIndex, path: &str, text: &str, word: Range<usize>) -> Vec<JavaMethod> {
    let rest = text[word.end..].split('\n').next().unwrap_or_default().trim();
    if !matches!(rest, "" | "}") {
        return Vec::new();
    }
    let mut from = word.start;
    let mut visibility = None;
    loop {
        let before = text[..from].trim_end();
        let at = before.rfind(|c: char| c.is_whitespace() || matches!(c, '{' | '}' | ';')).map_or(0, |i| i + 1);
        match &before[at..] {
            v @ ("public" | "protected") if visibility.is_none() => visibility = Some(v.to_owned()),
            "@Override" => {}
            _ => break,
        }
        from = at;
    }
    let line = text[..from].rfind('\n').map_or(0, |i| i + 1);
    let indent = &text[line..from];
    if !indent.trim().is_empty() {
        return Vec::new();
    }
    // Without what is typed of it, the class parses.
    let typed: String = text[from..word.end].chars().map(|c| if c == '\n' { "\n".to_owned() } else { " ".repeat(c.len_utf8()) }).collect();
    let blanked = format!("{}{typed}{}", &text[..from], &text[word.end..]);
    let Some(tree) = symbols::parse(Lang::Java, &blanked) else { return Vec::new() };
    // After a member or the body's `{`, directly in a class's body.
    let mut last = None;
    let mut at = from;
    while let Some(end) = blanked[..at].trim_end().len().checked_sub(1) {
        let Some(leaf) = tree.root_node().descendant_for_byte_range(end, end + 1) else { break };
        if leaf.kind().ends_with("comment") {
            at = leaf.start_byte();
            continue;
        }
        last = Some(&blanked[end..end + 1]);
        break;
    }
    if !matches!(last, Some("{" | "}" | ";")) {
        return Vec::new();
    }
    let mut node = tree.root_node().descendant_for_byte_range(from, from);
    let body = loop {
        let Some(n) = node else { return Vec::new() };
        match n.kind() {
            "class_body" | "enum_body_declarations" => break n,
            "ERROR" => node = n.parent(),
            _ => return Vec::new(),
        }
    };
    let slice = |n: tree_sitter::Node| blanked[n.byte_range()].to_owned();
    let Some(owner) = body.parent() else { return Vec::new() };
    let (name, header, is_enum) = match owner.kind() {
        "class_declaration" | "record_declaration" => (owner.child_by_field_name("name").map(slice), blanked[owner.start_byte()..body.start_byte()].to_owned(), false),
        "object_creation_expression" => (None, format!("class Anonymous extends {} ", owner.child_by_field_name("type").map(slice).unwrap_or_default()), false),
        "enum_body" => {
            let Some(declaration) = owner.parent() else { return Vec::new() };
            (declaration.child_by_field_name("name").map(slice), blanked[declaration.start_byte()..owner.start_byte()].to_owned(), true)
        }
        _ => return Vec::new(),
    };
    let unit = crate::domain::surround::indent_unit(text);
    let written = |code: String| code.replace('\n', &format!("\n{indent}")).replace(&format!("\n{indent}\n"), "\n\n");
    let (fields, methods, ranges) = java_members(body, &blanked);
    let declared = signatures(&ranges, &blanked);
    let mut out: Vec<JavaMethod> = super_members(index, &index.root, Lang::Java, path, &header)
        .into_iter()
        // `Enum` has these final.
        .filter(|(owner, m)| !(is_enum && owner == "Object" && m.name != "toString"))
        .filter(|(_, m)| visibility.as_ref().is_none_or(|v| m.keep.contains(v)))
        .filter(|(_, m)| !declared.iter().any(|d| ov::overrides(d, m, false)))
        .map(|(owner, m)| {
            // Without a generic method's own `<T>`, as IntelliJ's lookup.
            let shown: Vec<&str> = m.keep.iter().map(String::as_str).filter(|k| !k.starts_with('<')).chain(m.ty.as_deref()).chain([m.name.as_str()]).collect();
            JavaMethod {
                signature: shown.join(" "),
                name: m.name.clone(),
                tail: format!("({}) {{...}}", m.params.join(", ")),
                order: if m.is_abstract { 0 } else { 2 },
                owner: Some(owner),
                overriding: Overriding { from, code: written(ov::generate_with(&m, false, &unit, &ov::Options::default())), imports: m.imports.clone() },
            }
        })
        .collect();
    // Getters, and setters of what isn't final; none of a public constant.
    if visibility.as_deref() != Some("protected") && !text[from..word.start].contains("@Override") {
        let mut cursor = body.walk();
        let constants: Vec<String> = body.named_children(&mut cursor).filter(|m| m.kind() == "field_declaration").filter(|m| {
            let modifiers = m.named_child(0).filter(|c| c.kind() == "modifiers").map(slice).unwrap_or_default();
            ["public", "static", "final"].iter().all(|w| modifiers.split_whitespace().any(|x| x == *w))
        }).flat_map(|m| {
            let mut c = m.walk();
            m.named_children(&mut c).filter_map(|d| d.child_by_field_name("name").map(slice)).collect::<Vec<_>>()
        }).collect();
        let class = name.unwrap_or_default();
        for field in fields.iter().filter(|f| !constants.contains(&f.name)) {
            let accessors = [(Some(generate::Member::Getter), 0), ((!field.is_final).then_some(generate::Member::Setter), 1)];
            for (member, arity) in accessors.into_iter().filter_map(|(m, arity)| Some((m?, arity))) {
                let Some(code) = generate::generate(ImportStyle::Java, member, &class, 0, std::slice::from_ref(field), &unit).members.pop() else { continue };
                let Some((signature, parameters)) = code.split_once('(') else { continue };
                let name = signature.rsplit(' ').next().unwrap_or_default().to_owned();
                if methods.iter().zip(&declared).any(|(_, d)| d.0 == name && d.1.len() == arity) {
                    continue;
                }
                let tail = format!("({} {{...}}", parameters.split(" {").next().unwrap_or_default());
                out.push(JavaMethod { signature: signature.to_owned(), name, tail, owner: None, order: 1, overriding: Overriding { from, code: written(code), imports: Vec::new() } });
            }
        }
    }
    out
}

/// What may stand between the start of a member and its name.
const BEFORE_NAME: &[&str] = &["override", "public", "protected", "internal", "open", "final", "suspend", "operator", "infix", "inline", "abstract", "fun", "val", "var"];

/// The members a Kotlin class can override where the name `word` is typed:
/// at a member's start, or after `override fun `; what picking one writes
/// replaces what of its declaration is typed.
pub fn overridables(index: &ProjectIndex, path: &str, text: &str, word: Range<usize>) -> Vec<(String, Member, Overriding)> {
    let line = text[..word.start].rfind('\n').map_or(0, |i| i + 1);
    let from = word.start - text[line..word.start].trim_start().len();
    let typed: Vec<&str> = text[from..word.start].split_whitespace().collect();
    let rest = text[word.end..].split('\n').next().unwrap_or_default().trim();
    if typed.iter().any(|w| !BEFORE_NAME.contains(w)) || !matches!(rest, "" | "}") || path.ends_with(".kts") {
        return Vec::new();
    }
    // Without what is typed of it, the class parses.
    let blanked = format!("{}{}{}", &text[..from], " ".repeat(word.end - from), &text[word.end..]);
    if !crate::index::kotlin_syntax::declares(&blanked, from) {
        return Vec::new();
    }
    // In a class's or an object's body, not an object literal's or a file.
    let Some(tree) = symbols::parse(Lang::Kotlin, &blanked) else { return Vec::new() };
    let mut node = tree.root_node().descendant_for_byte_range(from, from);
    while let Some(n) = node {
        if matches!(n.kind(), "class_body" | "enum_class_body" | "object_literal") {
            break;
        }
        node = n.parent();
    }
    if !node.is_some_and(|n| n.kind() == "class_body" && n.parent().is_some_and(|p| matches!(p.kind(), "class_declaration" | "object_declaration" | "companion_object"))) {
        return Vec::new();
    }
    let unit = crate::domain::surround::indent_unit(text);
    let Ok(info) = class_at(Lang::Kotlin, &blanked, from, &unit) else { return Vec::new() };
    let properties = typed.iter().any(|w| matches!(*w, "val" | "var"));
    let functions = typed.contains(&"fun");
    let indent = &text[line..from];
    undeclared(index, &index.root, Lang::Kotlin, path, &info, &blanked)
        .into_iter()
        .filter(|(_, m)| match m.kind {
            ov::MemberKind::Fun => !properties,
            _ => !functions,
        })
        .map(|(owner, m)| {
            let qualifier = m.ambiguous.then(|| owner.clone());
            let code = ov::generate_with(&m, true, &unit, &ov::Options { qualifier, ..Default::default() });
            let code = code.replace('\n', &format!("\n{indent}"));
            let overriding = Overriding { from, code, imports: m.imports.clone() };
            (owner, m, overriding)
        })
        .collect()
}

/// The superclass (not an interface, `Any` or `Object`) of the class
/// with `class_header` and its constructors, as their parameter lists are
/// written, for Generate's constructors to call; none when it has only a
/// no-argument one (or isn't found).
pub fn super_constructors(index: &ProjectIndex, root: &Path, lang: Lang, from: &str, class_header: &str) -> Option<(String, Vec<Vec<String>>)> {
    let kotlin = lang == Lang::Kotlin;
    let family = lang.family();
    let header = class_header.split('{').next().unwrap_or(class_header);
    // Java names it after `extends`; Kotlin's is the supertype that's a class.
    let names: Vec<String> = if kotlin {
        ov::supertypes(header, true).into_iter().map(|s| s.name).collect()
    } else if header.split_whitespace().any(|w| w == "interface") {
        Vec::new()
    } else {
        header.split_once(" extends ").and_then(|(_, rest)| ov::supertypes(&format!("class X extends {}", rest.split(" implements ").next().unwrap_or(rest)), false).into_iter().next()).map(|s| s.name).into_iter().collect()
    };
    let rank = |path: &str| if path == from { 0 } else if dir_of(path) == dir_of(from) { 1 } else { 2 };
    for name in names {
        let Some((path, _, symbol)) = index.symbols_named(&name).filter(|(_, e, s)| s.kind.is_type() && s.container.is_none() && family.contains(&e.lang)).min_by_key(|(p, _, _)| rank(p)) else { continue };
        if symbol.kind == SymbolKind::Interface {
            continue;
        }
        let full = if ProjectIndex::is_external(path) { std::path::PathBuf::from(path) } else { root.join(path) };
        let Ok(source) = std::fs::read_to_string(full) else { continue };
        let line_start: usize = source.split_inclusive('\n').take(symbol.line as usize).map(str::len).sum();
        let Some(at) = source[line_start..].find(name.as_str()).map(|i| line_start + i) else { continue };
        let declaration = &source[line_start..at];
        if declaration.split_whitespace().any(|w| w == "interface") {
            continue;
        }
        let constructors = crate::domain::parameter_info::constructors(&source, at).unwrap_or_default();
        if constructors.iter().all(|c| c.is_empty()) {
            return None;
        }
        // Kotlin defaults aren't part of the type.
        let constructors = constructors.into_iter().map(|c| c.into_iter().map(|p| p.split(" = ").next().unwrap_or(&p).trim().to_owned()).collect()).collect();
        return Some((name, constructors));
    }
    None
}

/// The qualified name of a class a file of `header` names by its simple
/// name: imported by name, or a top-level class of the file's package.
fn qualified_name(index: &ProjectIndex, root: &Path, sources: &mut HashMap<String, Option<String>>, header: &imports::Header, name: &str, family: &[Lang]) -> Option<String> {
    if let Some((_, q)) = header.imports.iter().find(|(n, _)| n == name) {
        return Some(q.clone());
    }
    if header.package.is_empty() {
        return None;
    }
    let declared = index.symbols_named(name).filter(|(_, e, s)| s.kind.is_type() && s.container.is_none() && family.contains(&e.lang)).any(|(path, _, _)| {
        let source = sources.entry(path.to_owned()).or_insert_with(|| std::fs::read_to_string(root.join(path)).ok());
        source.as_deref().is_some_and(|s| imports::header(s).package == header.package)
    });
    declared.then(|| format!("{}.{name}", header.package))
}

/// `m` with the class's type arguments for its supertype's parameters,
/// which may already be marked nullable.
fn substituted(mut m: Member, map: &[(String, String)]) -> Member {
    let replace = |t: &String| ov::substitute(t, map).replace("??", "?");
    m.params = m.params.iter().map(replace).collect();
    m.ty = m.ty.as_ref().map(replace);
    m.keep = m.keep.iter().map(replace).collect();
    m
}

/// What to import for `name` in a signature rewritten from the other
/// language, `found` being what the supertype's file means by it.
fn imported_across(name: &str, found: Option<String>, kotlin: bool) -> Option<String> {
    const COLLECTIONS: &[&str] = &["Collection", "Iterator", "List", "ListIterator", "Map", "Set"];
    if kotlin {
        // Kotlin has these without an import, as its own types.
        return found.filter(|q| !q.starts_with("java.lang.") && !(q.starts_with("java.util.") && COLLECTIONS.contains(&name)));
    }
    found.or_else(|| {
        if COLLECTIONS.contains(&name) {
            Some(format!("java.util.{name}"))
        } else if name.strip_prefix("Function").is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit())) {
            Some(format!("kotlin.jvm.functions.{name}"))
        } else {
            (name == "Unit").then(|| "kotlin.Unit".to_owned())
        }
    })
}

/// The annotations of the Java member declared at `line`: on the lines
/// above it and before its name.
fn annotations(lines: &[&str], line: usize, header: &str) -> Vec<String> {
    let above = lines[..line.min(lines.len())].iter().rev().map(|l| l.trim()).take_while(|l| l.starts_with('@'));
    above.chain([header.trim()]).flat_map(|l| ov::split_annotations(l).0).collect()
}

/// A member's declaration from its line to where its body or initializer
/// starts, and whether it has one.
fn member_header(lines: &[&str], line: usize, kotlin: bool) -> Option<(String, bool)> {
    let mut text = String::new();
    let mut depth = 0i32;
    for l in lines.iter().skip(line).take(12) {
        for c in l.chars() {
            match c {
                '(' | '<' | '[' => depth += 1,
                ')' | '>' | ']' if depth > 0 => depth -= 1,
                '{' if depth == 0 => return Some((text, true)),
                '=' if depth == 0 && kotlin => return Some((text, true)),
                ';' if depth == 0 => return Some((text, false)),
                _ => {}
            }
            text.push(c);
        }
        if depth == 0 && kotlin {
            return Some((text, false));
        }
        text.push(' ');
    }
    (!text.is_empty()).then_some((text, false))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn qualifies_super_only_where_two_supertypes_have_a_body() {
        let lib = "package lib\n\nopen class Base {\n    open fun run() {}\n    open fun own() {}\n}\ninterface Task {\n    fun run() {}\n    fun stop()\n}\n";
        let dir = std::env::temp_dir().join(format!("junction-overrides-ambiguous-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(dir.join("lib")).unwrap();
        std::fs::write(dir.join("lib/Lib.kt"), lib).unwrap();
        std::process::Command::new("git").args(["init", "-q"]).current_dir(&dir).output().unwrap();
        let mut index = ProjectIndex::load(&dir);
        index.update(&|_, _| {});
        let members = super_members(&index, &dir, Lang::Kotlin, "lib/A.kt", "class A : Base(), Task {");
        let ambiguous: Vec<&str> = members.iter().filter(|(_, m)| m.ambiguous).map(|(_, m)| m.name.as_str()).collect();
        assert_eq!(ambiguous, ["run"]);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn reads_docs_and_imports() {
        let dir = std::env::temp_dir().join(format!("junction-overrides-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        let files = [
            ("lib/Shape.kt", "package com.example.lib\n\nimport com.example.model.Item\n\ninterface Shape {\n    /** The area. */\n    fun area(item: Item, unit: Unit2): Double\n}\n"),
            ("lib/Unit2.kt", "package com.example.lib\n\nclass Unit2\n"),
            ("model/Item.kt", "package com.example.model\n\nclass Item\n"),
        ];
        for (path, text) in files {
            let full = dir.join(path);
            std::fs::create_dir_all(full.parent().unwrap()).unwrap();
            std::fs::write(full, text).unwrap();
        }
        std::process::Command::new("git").args(["init", "-q"]).current_dir(&dir).output().unwrap();
        let mut index = ProjectIndex::load(&dir);
        index.update(&|_, _| {});
        let members = super_members(&index, &dir, Lang::Kotlin, "app/Circle.kt", "class Circle : Shape {");
        let (owner, area) = members.iter().find(|(_, m)| m.name == "area").unwrap();
        assert_eq!(owner, "Shape");
        assert_eq!(area.doc.as_deref(), Some("/** The area. */"));
        assert_eq!(area.imports, ["com.example.model.Item", "com.example.lib.Unit2"]);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn java_default_methods_go_through_their_interface() {
        let dir = std::env::temp_dir().join(format!("junction-overrides-java-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        let files = [
            ("a/Shape.java", "package a;\n\npublic interface Shape {\n    default String name() { return \"shape\"; }\n    double area();\n}\n"),
            ("a/Round.java", "package a;\n\npublic interface Round extends Shape {\n    default double radius() { return 1; }\n}\n"),
            ("a/Base.java", "package a;\n\npublic class Base implements Shape {\n    public double area() { return 0; }\n}\n"),
        ];
        for (path, text) in files {
            let full = dir.join(path);
            std::fs::create_dir_all(full.parent().unwrap()).unwrap();
            std::fs::write(full, text).unwrap();
        }
        std::process::Command::new("git").args(["init", "-q"]).current_dir(&dir).output().unwrap();
        let mut index = ProjectIndex::load(&dir);
        index.update(&|_, _| {});
        let through = |header: &str, name: &str| {
            let members = super_members(&index, &dir, Lang::Java, "a/C.java", header);
            members.into_iter().find(|(_, m)| m.name == name).map(|(_, m)| m.through)
        };
        // Directly, and inherited through another interface.
        assert_eq!(through("public class C implements Shape {", "name"), Some(Some("Shape".into())));
        assert_eq!(through("public class C implements Round {", "name"), Some(Some("Round".into())));
        assert_eq!(through("public class C implements Round {", "radius"), Some(Some("Round".into())));
        // Through a superclass: plain `super`.
        assert_eq!(through("public class C extends Base {", "name"), Some(None));
        assert_eq!(through("public class C extends Base {", "toString"), Some(None));
        let m = super_members(&index, &dir, Lang::Java, "a/C.java", "public class C implements Shape {").into_iter().find(|(_, m)| m.name == "name").unwrap().1;
        assert_eq!(ov::generate(&m, false, "    "), "@Override\npublic String name() {\n    return Shape.super.name();\n}");
        // Generate's constructors: the superclass's, not an interface's.
        let supers = |lang, header: &str| super_constructors(&index, &dir, lang, "a/C.java", header);
        assert_eq!(supers(Lang::Java, "public class C extends Base implements Shape {"), None);
        std::fs::write(dir.join("a/Animal.java"), "package a;\n\npublic class Animal {\n    public Animal(String name) {}\n    protected Animal(String name, int age) {}\n}\n").unwrap();
        std::fs::write(dir.join("a/Pet.kt"), "package a\n\nopen class Pet(val name: String, age: Int = 0) {\n    constructor(n: Int) : this(\"x\")\n}\n").unwrap();
        index.update(&|_, _| {});
        let supers = |lang, header: &str| super_constructors(&index, &dir, lang, "a/C.java", header);
        assert_eq!(supers(Lang::Java, "public class C extends Animal implements Shape {"), Some(("Animal".into(), vec![vec!["String name".into()], vec!["String name".into(), "int age".into()]])));
        assert_eq!(supers(Lang::Kotlin, "class Dog : Round, Pet {"), Some(("Pet".into(), vec![vec!["name: String".into(), "age: Int".into()], vec!["n: Int".into()]])));
        std::fs::remove_dir_all(dir).ok();
    }

    fn project(name: &str, files: &[(&str, &str)]) -> (std::path::PathBuf, ProjectIndex) {
        let dir = std::env::temp_dir().join(format!("junction-overrides-{name}-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        for (path, text) in files {
            let full = dir.join(path);
            std::fs::create_dir_all(full.parent().unwrap()).unwrap();
            std::fs::write(full, text).unwrap();
        }
        std::process::Command::new("git").args(["init", "-q"]).current_dir(&dir).output().unwrap();
        let mut index = ProjectIndex::load(&dir);
        index.update(&|_, _| {});
        (dir, index)
    }

    /// IntelliJ's `overrideImplement` cases with Java supertypes.
    #[test]
    fn kotlin_overrides_java_members() {
        let (dir, index) = project("kotlin-java", &[
            ("foo/Intf.java", "package foo;\n\nimport java.util.List;\nimport foo.model.Item;\n\npublic interface Intf<K> {\n    void fooBar(int i, String[] s, Object foo);\n    <T extends K> T onTypingEvent();\n    List<Item> items(List<String> x, String... object);\n}\n"),
            ("foo/model/Item.java", "package foo.model;\n\npublic class Item {}\n"),
            ("foo/Screen.java", "package foo;\n\nimport androidx.annotation.NonNull;\nimport androidx.annotation.Nullable;\n\npublic class Screen extends Base<Integer> {\n    @Override\n    @SuppressWarnings(\"unused\")\n    protected void onCreate(@Nullable Bundle state) {}\n    @NonNull\n    public String title(@NonNull String s1, @Nullable String s2) { return s1; }\n}\n"),
            ("foo/Base.java", "package foo;\n\npublic class Base<V> {\n    public V value(V fallback) { return fallback; }\n    public final void sealed() {}\n}\n"),
        ]);
        let written = |header: &str| {
            let members = super_members(&index, &dir, Lang::Kotlin, "app/Impl.kt", header);
            members.into_iter().filter(|(owner, _)| owner != "Any").map(|(_, m)| ov::generate(&m, true, "    ").lines().next().unwrap().to_owned()).collect::<Vec<_>>()
        };
        assert_eq!(
            written("class Impl : Intf<String> {"),
            [
                "override fun fooBar(i: Int, s: Array<out String?>?, foo: Any?) {",
                "override fun <T : String?> onTypingEvent(): T? {",
                "override fun items(x: List<String?>?, vararg `object`: String?): List<Item?>? {",
            ]
        );
        assert_eq!(
            written("class Impl : Screen() {"),
            ["override fun onCreate(state: Bundle?) {", "override fun title(s1: String, s2: String?): String {", "override fun value(fallback: Int?): Int? {"]
        );
        let members = super_members(&index, &dir, Lang::Kotlin, "app/Impl.kt", "class Impl : Intf<String> {");
        let items = &members.iter().find(|(_, m)| m.name == "items").unwrap().1;
        assert_eq!(items.imports, ["foo.model.Item"]);
        // What the class has, however it writes nullability, isn't offered.
        let text = "class Impl : Screen() {\n    override fun onCreate(state: Bundle) {}\n}\n";
        let info = class_at(Lang::Kotlin, text, text.find("override").unwrap(), "    ").unwrap();
        let left: Vec<String> = undeclared(&index, &dir, Lang::Kotlin, "app/Impl.kt", &info, text).into_iter().map(|(_, m)| m.name).collect();
        assert!(!left.contains(&"onCreate".to_owned()) && left.contains(&"title".to_owned()), "{left:?}");
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn java_overrides_kotlin_members() {
        let (dir, index) = project("java-kotlin", &[
            ("lib/Shape.kt", "package lib\n\ninterface Shape<T> {\n    var name: String\n    fun area(scale: Int, items: List<T>): Double\n    fun <R : Any> map(f: (T) -> R)\n    suspend fun load()\n}\n"),
        ]);
        let members = super_members(&index, &dir, Lang::Java, "app/Circle.java", "public class Circle implements Shape<String> {");
        let ours: Vec<&Member> = members.iter().filter(|(owner, _)| owner == "Shape").map(|(_, m)| m).collect();
        let written: Vec<String> = ours.iter().map(|m| ov::generate(m, false, "    ").lines().nth(1).unwrap().to_owned()).collect();
        assert_eq!(
            written,
            [
                "public String getName() {",
                "public void setName(String value) {",
                "public double area(int scale, List<String> items) {",
                "public <R> void map(Function1<? super String, ? extends R> f) {",
            ]
        );
        assert_eq!(ours[2].imports, ["java.util.List"]);
        assert_eq!(ours[3].imports, ["kotlin.jvm.functions.Function1"]);
        std::fs::remove_dir_all(dir).ok();
    }
}
