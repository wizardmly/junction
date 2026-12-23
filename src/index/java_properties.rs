//! The Kotlin uses of a Java getter or setter as a property: `label.text`
//! for `getText()`, `label.text = …` for `setText(…)`.

use std::collections::HashMap;
use std::path::Path;

use super::lang::Lang;
use super::nav::{self, Target, Usage, owned_by, with_supers};
use super::store::ProjectIndex;
use crate::domain::java_in_kotlin;
use crate::domain::rename::offset_of;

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
}
