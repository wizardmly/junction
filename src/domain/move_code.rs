//! Moving Java and Kotlin files to another package: the text edits of
//! Android Studio's Move refactoring (package statement, qualified names,
//! imports).

use std::collections::BTreeMap;

use regex::Regex;

use super::imports::{ImportStyle, header, import_edit};
use super::rename::{package_of, quoted};

/// The package a folder under a source root stands for
/// (`app/src/main/java/a/b` is `a.b`, the root itself the default one).
pub fn folder_package(dir: &str) -> Option<String> {
    let (_, package) = package_of(&format!("{dir}/_"))?;
    Some(package.strip_suffix('_')?.trim_end_matches('.').to_owned())
}

pub fn qualified(package: &str, name: &str) -> String {
    if package.is_empty() { name.to_owned() } else { format!("{package}.{name}") }
}

fn ident(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Writes each qualified name of `renames` (old → new) as its new one,
/// where it's written whole: not the tail of a longer name.
pub fn requalify(text: &str, renames: &BTreeMap<String, String>) -> String {
    if renames.is_empty() {
        return text.to_owned();
    }
    // Longest first: `a.b.C.D` before `a.b.C`.
    let mut olds: Vec<&String> = renames.keys().collect();
    olds.sort_by_key(|o| std::cmp::Reverse(o.len()));
    let pattern = olds.iter().map(|o| regex::escape(o)).collect::<Vec<_>>().join("|");
    let Ok(re) = Regex::new(&pattern) else { return text.to_owned() };
    let mut out = String::with_capacity(text.len());
    let mut copied = 0;
    for m in re.find_iter(text) {
        let joined = |c: char| ident(c) || c == '.' || c == '$';
        if text[..m.start()].ends_with(joined) || !m.as_str().ends_with('*') && text[m.end()..].starts_with(ident) {
            continue;
        }
        out.push_str(&text[copied..m.start()]);
        out.push_str(&renames[m.as_str()]);
        copied = m.end();
    }
    out.push_str(&text[copied..]);
    out
}

/// Class names a module's XML writes relative to its `namespace`
/// (`android:name=".ui.Page"`); in the manifest (`bare`) also without the
/// leading dot, for a class of the namespace itself.
pub fn requalify_relative(text: &str, namespace: &str, renames: &BTreeMap<String, String>, bare: bool) -> String {
    let mut out = text.to_owned();
    let under = |q: &str| q.strip_prefix(namespace).and_then(|r| r.strip_prefix('.')).map(str::to_owned);
    for (old, new) in renames {
        let Some(relative) = under(old) else { continue };
        let written = under(new).map_or_else(|| new.clone(), |r| format!(".{r}"));
        let mut forms = vec![(format!("=\".{relative}"), format!("=\"{written}"))];
        if bare && !relative.contains('.') {
            forms.extend(["android:name", "android:targetActivity"].map(|a| (format!("{a}=\"{relative}"), format!("{a}=\"{written}"))));
        }
        for (from, to) in forms {
            let mut result = String::with_capacity(out.len());
            let mut copied = 0;
            for (at, _) in out.match_indices(&from) {
                if matches!(out[at + from.len()..].chars().next(), Some('"' | '$')) {
                    result.push_str(&out[copied..at]);
                    result.push_str(&to);
                    copied = at + from.len();
                }
            }
            result.push_str(&out[copied..]);
            out = result;
        }
    }
    out
}

/// The file's package statement naming `package`: rewritten, added, or
/// (for the default package) removed.
pub fn set_package(text: &str, kotlin: bool, package: &str) -> String {
    let name = if kotlin { package.split('.').map(quoted).collect::<Vec<_>>().join(".") } else { package.to_owned() };
    let mut offset = 0;
    let mut insert = None;
    let mut in_comment = false;
    for line in text.split_inclusive('\n') {
        let trimmed = line.trim();
        if in_comment {
            in_comment = !trimmed.contains("*/");
        } else if let Some(rest) = trimmed.strip_prefix("package ") {
            let start = offset + (line.len() - line.trim_start().len());
            if package.is_empty() {
                let after = &text[offset + line.len()..];
                let blank = after.len() - after.trim_start_matches(['\r', '\n']).len();
                return format!("{}{}", &text[..offset], &after[blank..]);
            }
            let written = rest.split([';', '/']).next().unwrap_or_default().trim_end();
            let at = start + trimmed.len() - rest.len();
            return format!("{}{name}{}", &text[..at], &text[at + written.len()..]);
        } else if trimmed.starts_with("/*") {
            in_comment = !trimmed.contains("*/");
        } else if !(trimmed.is_empty() || trimmed.starts_with("//") || trimmed.starts_with('@')) {
            insert.get_or_insert(offset);
            break;
        }
        offset += line.len();
    }
    if package.is_empty() {
        return text.to_owned();
    }
    let at = insert.unwrap_or(text.len());
    let end = if kotlin { "" } else { ";" };
    format!("{}package {name}{end}\n\n{}", &text[..at], &text[at..])
}

/// Removes the single-name imports (no alias, not static) `drop` picks.
pub fn drop_imports(text: &str, drop: impl Fn(&str) -> bool) -> String {
    let mut out: Vec<&str> = Vec::new();
    let mut dropped = false;
    for line in text.split_inclusive('\n') {
        let imported = line.trim().strip_prefix("import ").map(|r| r.trim_end_matches(';').trim().replace('`', ""));
        if imported.is_some_and(|q| !q.contains(char::is_whitespace) && !q.ends_with('*') && drop(&q)) {
            dropped = true;
            continue;
        }
        // One blank line, not two, where the imports were.
        if dropped && line.trim().is_empty() && out.last().is_some_and(|l| l.trim().is_empty()) {
            continue;
        }
        dropped = false;
        out.push(line);
    }
    out.concat()
}

/// Imports the `names` (qualified) the file doesn't see yet.
pub fn add_imports(text: &str, style: ImportStyle, package: &str, names: impl IntoIterator<Item = String>) -> String {
    let mut out = text.to_owned();
    for name in names {
        let Some((from, simple)) = name.rsplit_once('.') else { continue };
        let seen = header(&out);
        if from == package || seen.wildcards.iter().any(|w| w == from) || seen.imports.iter().any(|(n, q)| n == simple && *q == name) {
            continue;
        }
        let (at, line) = import_edit(style, &out, &name);
        out.insert_str(at, &line);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn renames(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
        pairs.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect()
    }

    #[test]
    fn reads_a_folders_package() {
        assert_eq!(folder_package("app/src/main/java/a/b").as_deref(), Some("a.b"));
        assert_eq!(folder_package("app/src/main/kotlin").as_deref(), Some(""));
        assert_eq!(folder_package("app/src/main/res"), None);
        assert_eq!(folder_package("app"), None);
    }

    #[test]
    fn rewrites_whole_qualified_names() {
        let map = renames(&[("a.ui.Page", "a.home.Page"), ("a.ui.*", "a.home.*")]);
        let text = "import a.ui.Page\nimport a.ui.*\nimport a.ui.PageTwo\nval x = a.ui.Page.Kind\nval y = b.a.ui.Page\n<a.ui.Page$Inner />\n";
        assert_eq!(requalify(text, &map), "import a.home.Page\nimport a.home.*\nimport a.ui.PageTwo\nval x = a.home.Page.Kind\nval y = b.a.ui.Page\n<a.home.Page$Inner />\n");
    }

    #[test]
    fn rewrites_names_relative_to_the_namespace() {
        let map = renames(&[("a.app.Main", "a.app.home.Main"), ("a.app.ui.Page", "lib.Page")]);
        let text = r#"<activity android:name=".Main" /><activity android:name="Main" /><a android:name=".ui.Page" /><b x=".MainTwo" />"#;
        assert_eq!(requalify_relative(text, "a.app", &map, true), r#"<activity android:name=".home.Main" /><activity android:name=".home.Main" /><a android:name="lib.Page" /><b x=".MainTwo" />"#);
    }

    #[test]
    fn sets_the_package_statement() {
        assert_eq!(set_package("// c\npackage a.b\n\nclass C\n", true, "x.y"), "// c\npackage x.y\n\nclass C\n");
        assert_eq!(set_package("package a.b;\nclass C {}\n", false, "x"), "package x;\nclass C {}\n");
        assert_eq!(set_package("/*\n * package no\n */\nimport q\n", true, "x"), "/*\n * package no\n */\npackage x\n\nimport q\n");
        assert_eq!(set_package("package a\n\nclass C\n", true, ""), "class C\n");
        assert_eq!(set_package("class C\n", true, "a.in"), "package a.`in`\n\nclass C\n");
    }

    #[test]
    fn adds_and_drops_imports() {
        let text = "package p\n\nimport p.Near\n\nclass C\n";
        assert_eq!(drop_imports(text, |q| q == "p.Near"), "package p\n\nclass C\n");
        let added = add_imports(text, ImportStyle::Kotlin, "p", ["p.Own".to_owned(), "q.Far".to_owned(), "q.Far".to_owned()]);
        assert_eq!(added, "package p\n\nimport p.Near\nimport q.Far\n\nclass C\n");
    }
}
