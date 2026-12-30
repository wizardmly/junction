//! Refactor › Remove Unused Resources (Android's `UnusedResources` lint):
//! the resources nothing leads to from the code, the manifests and the
//! build scripts. What a resource refers to is used only when the resource
//! is. Wherever it can't be told, a resource counts as used.

use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::sync::LazyLock;

use regex::Regex;

use super::android_resources::{binding_class, field_name, file_resource, values_folder, Declaration, ResourceRef};

/// The kinds looked at; ids, attributes and styleables stay.
const KINDS: [&str; 21] = ["anim", "animator", "array", "bool", "color", "dimen", "drawable", "font", "fraction", "integer", "interpolator", "layout", "menu", "mipmap", "navigation", "plurals", "raw", "string", "style", "transition", "xml"];

/// Files that can name a resource.
pub fn names_resources(path: &str) -> bool {
    [".kt", ".kts", ".java", ".gradle", ".xml"].iter().any(|end| path.ends_with(end))
}

static XML_REF: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[@?]\+?(?:([\w.]+):)?([a-z]+)/([\w.]+)").unwrap());
static CODE_REF: LazyLock<Regex> = LazyLock::new(|| Regex::new(&format!(r"\b({})\s*[./]\s*([A-Za-z_]\w*)", KINDS.join("|"))).unwrap());
static STAR_IMPORT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)^\s*import\s+(?:static\s+)?[\w.]*\bR\.(\w+)\.\*").unwrap());
static WORD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[A-Za-z_]\w*").unwrap());
static LITERAL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#""([A-Za-z_][\w.]*)""#).unwrap());
static KEEP: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"tools:keep\s*=\s*"([^"]*)""#).unwrap());
static PUBLIC: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<public\s[^>]*>").unwrap());
static IGNORED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"tools:ignore\s*=\s*"[^"]*\bUnusedResources\b"#).unwrap());

type Key = (String, String);

fn key(kind: &str, name: &str) -> Key {
    let r = ResourceRef::new(kind, name);
    (r.kind.to_string(), r.name.to_string())
}

/// The `@kind/name`s written in a piece of XML, the framework's aside.
fn xml_refs(text: &str) -> impl Iterator<Item = Key> + '_ {
    XML_REF.captures_iter(text).filter(|c| c.get(1).is_none_or(|package| package.as_str() != "android")).map(|c| key(&c[2], &c[3]))
}

/// The value of `name="…"` in a start tag.
fn attribute<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let at = tag.match_indices(name).find(|(i, _)| tag[..*i].ends_with(char::is_whitespace) && tag[i + name.len()..].trim_start().starts_with('='))?.0;
    let value = tag[at + name.len()..].trim_start().strip_prefix('=')?.trim_start();
    let quote = value.chars().next().filter(|c| matches!(c, '"' | '\''))?;
    value[1..].split(quote).next()
}

/// Where the tag that opens at `start` ends, past its `>`; and whether it
/// closes itself.
fn tag_end(text: &str, start: usize) -> Option<(usize, bool)> {
    let mut quote = None;
    for (i, c) in text[start..].char_indices() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (None, '"' | '\'') => quote = Some(c),
            (None, '>') => return Some((start + i + 1, text[..start + i].ends_with('/'))),
            _ => {}
        }
    }
    None
}

/// The element whose start tag holds `inside`: from its `<` past its end.
pub fn element_at(text: &str, inside: usize) -> Option<Range<usize>> {
    let start = text.get(..inside)?.rfind('<')?;
    let tag: &str = text[start + 1..].split(|c: char| c.is_whitespace() || c == '/' || c == '>').next()?;
    let (mut at, closed) = tag_end(text, start)?;
    if closed {
        return Some(start..at);
    }
    let mut depth = 1;
    while let Some(lt) = text[at..].find('<').map(|i| at + i) {
        let rest = &text[lt..];
        let skip = [("<!--", "-->"), ("<![CDATA[", "]]>")].into_iter().find(|(open, _)| rest.starts_with(open));
        if let Some((open, close)) = skip {
            at = lt + open.len() + text[lt + open.len()..].find(close)? + close.len();
            continue;
        }
        let (end, closes_itself) = tag_end(text, lt)?;
        let named = |s: &str| s.strip_prefix(tag).is_some_and(|after| after.starts_with(|c: char| c.is_whitespace() || c == '/' || c == '>'));
        if rest.strip_prefix("</").is_some_and(named) {
            depth -= 1;
            if depth == 0 {
                return Some(start..end);
            }
        } else if !closes_itself && named(&rest[1..]) {
            depth += 1;
        }
        at = end;
    }
    None
}

/// The byte offset of a 0-based line and character column.
fn offset_of(text: &str, line: u32, col: u32) -> Option<usize> {
    let mut start = 0;
    for _ in 0..line {
        start += text[start..].find('\n')? + 1;
    }
    let inside = &text[start..];
    Some(start + inside.char_indices().nth(col as usize).map_or(inside.len(), |(i, _)| i))
}

/// The resources a style takes from: its `parent`, else the name before
/// the last dot.
fn style_parents(tag: &str) -> Option<Key> {
    let name = attribute(tag, "name")?;
    match attribute(tag, "parent") {
        // `@style/x` is found as any reference is.
        Some(parent) if parent.is_empty() || parent.starts_with('@') || parent.starts_with("android:") => None,
        Some(parent) => Some(key("style", parent)),
        None => name.rsplit_once('.').map(|(before, _)| key("style", before)),
    }
}

/// What leads where.
#[derive(Default)]
struct Graph {
    /// What is used whatever else is.
    used: Vec<Key>,
    refers: HashMap<Key, Vec<Key>>,
    /// `tools:keep`'s patterns.
    keep: Vec<(String, Regex)>,
}

impl Graph {
    fn keep_and_public(&mut self, text: &str) {
        for found in KEEP.captures_iter(text) {
            for pattern in found[1].split(',') {
                let Some((kind, name)) = pattern.trim().trim_start_matches('@').split_once('/') else { continue };
                let name = regex::escape(&field_name(name)).replace(r"\*", ".*");
                if let Ok(name) = Regex::new(&format!("^{name}$")) {
                    self.keep.push((kind.to_owned(), name));
                }
            }
        }
        for tag in PUBLIC.find_iter(text) {
            if let (Some(kind), Some(name)) = (attribute(tag.as_str(), "type"), attribute(tag.as_str(), "name")) {
                self.used.push(key(kind, name));
            }
        }
    }

    /// A values file: each entry's references are its own, the rest are
    /// used.
    fn values(&mut self, text: &str, entries: &[&Declaration]) {
        let mut taken: Vec<Range<usize>> = Vec::new();
        let ignored_whole = text.find("<resources").and_then(|at| tag_end(text, at).map(|(end, _)| IGNORED.is_match(&text[at..end]))).unwrap_or(false);
        for d in entries {
            let Some(element) = offset_of(text, d.line, d.col).and_then(|at| element_at(text, at)) else { continue };
            let own = key(&d.resource.kind, &d.resource.name);
            let body = &text[element.clone()];
            let tag = tag_end(text, element.start).map_or(body, |(end, _)| &text[element.start..end]);
            let mut refs: Vec<Key> = xml_refs(body).collect();
            if &*d.resource.kind == "style" {
                refs.extend(style_parents(tag));
            }
            if ignored_whole || IGNORED.is_match(tag) {
                self.used.push(own.clone());
            }
            self.refers.entry(own).or_default().extend(refs);
            taken.push(element);
        }
        taken.sort_by_key(|r| r.start);
        let mut at = 0;
        for range in taken {
            if range.start >= at {
                self.used.extend(xml_refs(&text[at..range.start]));
                at = range.end;
            }
        }
        self.used.extend(xml_refs(&text[at..]));
    }

    /// Code and build scripts: every `R.kind.name` (under any name for
    /// `R`), a layout's binding class, and what a name looked up at run
    /// time could be.
    fn code(&mut self, text: &str, bindings: &HashMap<String, String>, names: &HashMap<String, Vec<Key>>) {
        self.used.extend(CODE_REF.captures_iter(text).map(|c| key(&c[1], &c[2])));
        self.used.extend(xml_refs(text));
        let stars: Vec<String> = STAR_IMPORT.captures_iter(text).map(|c| c[1].to_owned()).collect();
        for word in WORD.find_iter(text).map(|m| m.as_str()) {
            if let Some(layout) = bindings.get(word) {
                self.used.push(key("layout", layout));
            }
            self.used.extend(stars.iter().map(|kind| key(kind, word)));
        }
        if text.contains("getIdentifier") {
            for literal in LITERAL.captures_iter(text) {
                self.used.extend(names.get(&field_name(&literal[1])).into_iter().flatten().cloned());
            }
        }
    }

    fn reached(mut self) -> HashSet<Key> {
        let mut reached = HashSet::new();
        let mut next = std::mem::take(&mut self.used);
        while let Some(k) = next.pop() {
            if reached.insert(k.clone()) {
                next.extend(self.refers.get(&k).into_iter().flatten().cloned());
            }
        }
        reached
    }
}

/// The declarations of the resources nothing uses, by file and line.
/// `declarations` is every one the project and its libraries have (what a
/// library also declares overrides it, or is overridden: used), `files`
/// every file of the project that [`names_resources`], with its text;
/// `external` tells a library's path.
pub fn unused(declarations: &[Declaration], files: &[(String, String)], external: &dyn Fn(&str) -> bool) -> Vec<Declaration> {
    let candidates: Vec<&Declaration> = declarations.iter().filter(|d| KINDS.contains(&&*d.resource.kind)).collect();
    let of_key = |d: &Declaration| key(&d.resource.kind, &d.resource.name);
    let mut graph = Graph::default();
    let mut bindings = HashMap::new();
    let mut names: HashMap<String, Vec<Key>> = HashMap::new();
    let mut entries: HashMap<&str, Vec<&Declaration>> = HashMap::new();
    for d in &candidates {
        if external(&d.path) {
            graph.used.push(of_key(d));
            continue;
        }
        if &*d.resource.kind == "layout" {
            bindings.insert(binding_class(&d.resource.name), d.resource.name.to_string());
        }
        names.entry(d.resource.name.to_string()).or_default().push(of_key(d));
        if values_folder(&d.path).is_some() {
            entries.entry(&d.path).or_default().push(d);
        }
    }
    for (path, text) in files {
        if !path.ends_with(".xml") {
            graph.code(text, &bindings, &names);
            continue;
        }
        graph.keep_and_public(text);
        if values_folder(path).is_some() {
            graph.values(text, entries.get(path.as_str()).map_or(&[][..], |v| v));
        } else if let Some((own, _)) = file_resource(path) {
            let own = key(&own.kind, &own.name);
            // `res/raw/keep.xml` is there for the build's shrinker.
            if IGNORED.is_match(text) || !KINDS.contains(&own.0.as_str()) || text.contains("tools:keep") || text.contains("tools:discard") {
                graph.used.push(own.clone());
            }
            graph.refers.entry(own).or_default().extend(xml_refs(text));
        } else {
            graph.used.extend(xml_refs(text));
        }
    }
    let keep = std::mem::take(&mut graph.keep);
    let kept = |k: &Key| keep.iter().any(|(kind, name)| *kind == k.0 && name.is_match(&k.1));
    // What `tools:keep` keeps, keeps what it refers to.
    graph.used.extend(candidates.iter().map(|d| of_key(d)).filter(|k| kept(k)));
    let reached = graph.reached();
    let mut out: Vec<Declaration> = candidates.into_iter().filter(|d| !external(&d.path) && !reached.contains(&of_key(d))).cloned().collect();
    out.sort_by(|a, b| (&a.path, a.line, a.col).cmp(&(&b.path, b.line, b.col)));
    out
}

/// A values file without the entries whose names are at `at` (0-based line
/// and character column); None when no entry is left.
pub fn remove_entries(text: &str, at: &[(u32, u32)]) -> Option<String> {
    let mut ranges: Vec<Range<usize>> = at.iter().filter_map(|&(line, col)| element_at(text, offset_of(text, line, col)?)).collect();
    ranges.sort_by_key(|r| r.start);
    ranges.dedup_by_key(|r| r.start);
    let mut out = text.to_owned();
    for mut range in ranges.into_iter().rev() {
        // With its line, when it has the line to itself.
        let line = out[..range.start].rfind('\n').map_or(0, |i| i + 1);
        let end = out[range.end..].find('\n').map_or(out.len(), |i| range.end + i + 1);
        if out[line..range.start].trim().is_empty() && out[range.end..end].trim().is_empty() {
            range = line..end;
        }
        out.replace_range(range, "");
    }
    // Comments and the root are all that's left?
    static COMMENTS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)<!--.*?-->|<\?xml.*?\?>").unwrap());
    static EMPTY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)^\s*(?:<resources[^>]*/>|<resources[^>]*>\s*</resources>)\s*$").unwrap());
    (!EMPTY.is_match(&COMMENTS.replace_all(&out, ""))).then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::android_resources::parse_values;

    fn declarations(files: &[(&str, &str)]) -> Vec<Declaration> {
        let mut out = Vec::new();
        for (path, text) in files {
            let folder: std::sync::Arc<str> = path.rsplit('/').nth(1).unwrap_or_default().into();
            let declaration = |resource, line: u32, col: u32| Declaration { resource, path: (*path).into(), folder: folder.clone(), line, col, value: None };
            if values_folder(path).is_some() {
                for (resource, at, _) in parse_values(text) {
                    let line = text[..at].matches('\n').count() as u32;
                    let col = text[..at].rsplit('\n').next().unwrap().chars().count() as u32;
                    out.push(declaration(resource, line, col));
                }
            } else if let Some((resource, _)) = file_resource(path) {
                out.push(declaration(resource, 0, 0));
            }
        }
        out
    }

    fn names(files: &[(&str, &str)]) -> Vec<String> {
        let owned: Vec<(String, String)> = files.iter().map(|(p, t)| (p.to_string(), t.to_string())).collect();
        let found = unused(&declarations(files), &owned, &|p| p.starts_with('/'));
        let mut names: Vec<String> = found.iter().map(|d| format!("{}/{}", d.resource.kind, d.resource.name)).collect();
        names.sort();
        names.dedup();
        names
    }

    #[test]
    fn what_nothing_leads_to_is_unused() {
        let strings = "<resources>\n    <string name=\"used\">a</string>\n    <string name=\"alias\">@string/target</string>\n    <string name=\"target\">b</string>\n    <string name=\"dead\">@string/dead_target</string>\n    <string name=\"dead_target\">c</string>\n    <string name=\"kept_x\">d</string>\n    <string name=\"by_name\">e</string>\n    <string name=\"aliased\">f</string>\n    <string name=\"ignored\" tools:ignore=\"UnusedResources\">g</string>\n    <string name=\"library_too\">h</string>\n</resources>\n";
        let themes = "<resources>\n    <style name=\"Base\"/>\n    <style name=\"Base.App\" parent=\"\"/>\n    <style name=\"Base.App.Dark\">\n        <item name=\"android:x\">@color/ink</item>\n    </style>\n    <style name=\"Old\" parent=\"@style/Older\"/>\n    <style name=\"Older\"/>\n    <color name=\"ink\">#000</color>\n</resources>\n";
        let files: &[(&str, &str)] = &[
            ("app/src/main/res/values/strings.xml", strings),
            ("app/src/main/res/values/themes.xml", themes),
            ("/lib/res/values/values.xml", "<resources><string name=\"library_too\">h</string></resources>"),
            ("app/src/main/res/raw/keep.xml", "<resources tools:keep=\"@string/kept_*\"/>"),
            ("app/src/main/res/layout/activity_main.xml", "<View android:background=\"@drawable/bg\" android:id=\"@+id/root\"/>"),
            ("app/src/main/res/layout/orphan.xml", "<View android:background=\"@drawable/orphan_bg\"/>"),
            ("app/src/main/res/drawable/bg.xml", "<shape/>"),
            ("app/src/main/res/drawable/orphan_bg.xml", "<shape/>"),
            ("app/src/main/AndroidManifest.xml", "<application android:theme=\"@style/Base.App.Dark\"/>"),
            ("app/src/main/java/A.kt", "import a.R as AppR\nfun a() {\n    ActivityMainBinding.inflate(i)\n    use(R.string.used, AppR.string.aliased, R.string.alias)\n    res.getIdentifier(\"by_name\", \"string\", pkg)\n}\n"),
        ];
        assert_eq!(names(files), ["drawable/orphan_bg", "layout/orphan", "string/dead", "string/dead_target", "style/Base", "style/Old", "style/Older"]);
    }

    #[test]
    fn a_star_import_names_resources_bare() {
        let files: &[(&str, &str)] = &[
            ("app/src/main/res/values/colors.xml", "<resources>\n    <color name=\"ink\">#000</color>\n    <color name=\"sky\">#00f</color>\n</resources>\n"),
            ("app/src/main/java/A.java", "import static com.app.R.color.*;\nclass A { int c = ink; }\n"),
        ];
        assert_eq!(names(files), ["color/sky"]);
    }

    #[test]
    fn entries_go_with_their_lines() {
        let text = "<?xml version=\"1.0\"?>\n<resources>\n    <string name=\"a\">a</string>\n    <plurals name=\"b\">\n        <item quantity=\"one\">b</item>\n    </plurals>\n    <!-- c -->\n    <string name=\"c\">c</string>\n</resources>\n";
        // The names' places: lines 3 and 2.
        assert_eq!(remove_entries(text, &[(3, 19), (2, 18)]).unwrap(), "<?xml version=\"1.0\"?>\n<resources>\n    <!-- c -->\n    <string name=\"c\">c</string>\n</resources>\n");
        assert_eq!(remove_entries(text, &[(3, 19), (2, 18), (7, 18)]), None);
    }
}
