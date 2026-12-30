//! Completing `R.`, `R.string.` and `android.R.` in Kotlin and Java: where
//! the caret is, and which of the resources to list there.

use std::collections::HashSet;
use std::sync::LazyLock;

use regex::Regex;

/// The `R` classes' nested ones.
const KINDS: [&str; 24] = ["anim", "animator", "array", "attr", "bool", "color", "dimen", "drawable", "font", "fraction", "id", "integer", "interpolator", "layout", "menu", "mipmap", "navigation", "plurals", "raw", "string", "style", "styleable", "transition", "xml"];

/// A caret after `R.` or `R.<type>.`.
#[derive(Debug, PartialEq, Eq)]
pub struct Site {
    /// `android.R`, the SDK's.
    pub framework: bool,
    /// The package of the `R` meant, when an import or the reference says.
    pub package: Option<String>,
    /// The file says which `R` it is: nothing to import.
    pub imported: bool,
    /// None on `R.`, which lists the types.
    pub kind: Option<String>,
    /// Where the typed name starts.
    pub start: usize,
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// `text` without the identifier ending it, and that identifier.
fn last_word(text: &str) -> (&str, &str) {
    let at = text.char_indices().rev().take_while(|(_, c)| is_word(*c)).last().map_or(text.len(), |(i, _)| i);
    text.split_at(at)
}

/// The `R` reference being typed at `offset`, if one is.
pub fn site(text: &str, offset: usize) -> Option<Site> {
    let (before, _) = last_word(&text[..offset]);
    let start = before.len();
    let (rest, word) = last_word(before.strip_suffix('.')?);
    if word.is_empty() {
        return None;
    }
    let header = super::imports::header(text);
    let is_r = |name: &str| name == "R" || header.imports.iter().any(|(n, q)| n == name && q.ends_with(".R"));
    // `R.string.` before `R.`: `R.R` is no type.
    let (kind, rest, r) = match rest.strip_suffix('.').map(last_word) {
        Some((outer, r)) if KINDS.contains(&word) && is_r(r) => (Some(word.to_owned()), outer, r),
        _ if is_r(word) => (None, rest, word),
        _ => return None,
    };
    // What the reference itself says of the package: `a.b.R.`.
    let mut qualifier: Vec<&str> = Vec::new();
    let mut head = rest;
    while let Some(more) = head.strip_suffix('.') {
        let (more, part) = last_word(more);
        if part.is_empty() {
            return None;
        }
        qualifier.push(part);
        head = more;
    }
    if head.ends_with("::") {
        return None;
    }
    qualifier.reverse();
    let written = (!qualifier.is_empty()).then(|| qualifier.join("."));
    // `x.fooR.`: a member that happens to be called as an alias is.
    if written.is_some() && r != "R" {
        return None;
    }
    let by_import = header.imports.iter().find(|(n, _)| n == r).and_then(|(_, q)| q.strip_suffix(".R")).map(str::to_owned);
    let imported = written.is_some() || by_import.is_some();
    let package = written.or(by_import);
    let framework = package.as_deref() == Some("android");
    Some(Site { framework, package, imported, kind, start })
}

/// What `typed` lists of the resources `(type, name)`: the types when
/// `kind` is None, else that type's names; the best matches first.
pub fn listed<'a>(kind: Option<&str>, typed: &str, resources: impl Iterator<Item = (&'a str, &'a str)>) -> Vec<String> {
    let names: HashSet<&str> = match kind {
        None => resources.map(|(kind, _)| kind).filter(|k| KINDS.contains(k)).collect(),
        Some(kind) => resources.filter(|(k, _)| *k == kind).map(|(_, name)| name).collect(),
    };
    let mut scored: Vec<(i32, &str)> = names.into_iter().filter_map(|n| Some((super::completion::match_score(typed, n)?, n))).collect();
    scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(b.1)));
    scored.into_iter().map(|(_, n)| n.to_owned()).collect()
}

/// Whether the file at `path` is of the module in `folder` ("" for the
/// root project), a module inside it apart.
pub fn in_module(path: &str, folder: &str) -> bool {
    let inside = if folder.is_empty() { Some(path) } else { path.strip_prefix(folder).and_then(|p| p.strip_prefix('/')) };
    inside.is_some_and(|p| p.starts_with("src/"))
}

/// Whether `gradle.properties` leaves a module's `R` with its
/// dependencies' resources too (`android.nonTransitiveRClass=false`).
pub fn transitive_r(properties: &str) -> bool {
    properties.lines().filter_map(|l| l.split_once('=')).any(|(key, value)| key.trim() == "android.nonTransitiveRClass" && value.trim() == "false")
}

static PUBLIC: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<(/?)((?:staging-)?public(?:-group)?)\b([^>]*)>").unwrap());
static ATTRIBUTE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"\b(type|name)\s*=\s*"([^"]*)""#).unwrap());

/// The `(type, name)` pairs a framework `values/public*.xml` makes public,
/// named as `R` spells them.
pub fn public_names(xml: &str) -> HashSet<(String, String)> {
    let mut out = HashSet::new();
    let mut group: Option<String> = None;
    for c in PUBLIC.captures_iter(xml) {
        let (closes, tag, attributes) = (&c[1] == "/", &c[2], &c[3]);
        if closes {
            group = None;
            continue;
        }
        let of = |key: &str| ATTRIBUTE.captures_iter(attributes).find(|a| &a[1] == key).map(|a| a[2].to_owned());
        if tag.ends_with("-group") {
            group = of("type");
        } else if let (Some(kind), Some(name)) = (of("type").or_else(|| group.clone()), of("name")) {
            out.insert((kind, super::android_resources::field_name(&name)));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(text: &str) -> Option<Site> {
        site(&text.replacen('|', "", 1), text.find('|').unwrap())
    }

    #[test]
    fn sites_after_r() {
        let got = at("val a = R.|").unwrap();
        assert_eq!((got.framework, got.package, got.imported, got.kind, got.start), (false, None, false, None, 10));
        let got = at("val a = R.string.app|").unwrap();
        assert_eq!((got.kind.as_deref(), got.start), (Some("string"), 17));
        assert!(at("val a = android.R.string.|").unwrap().framework);
        assert!(at("import android.R\nval a = R.layout.|").unwrap().framework);
        assert_eq!(at("val a = a.b.R.color.|").unwrap().package.as_deref(), Some("a.b"));
        let got = at("import a.feature.R as featureR\nval a = featureR.string.|").unwrap();
        assert_eq!((got.package.as_deref(), got.imported), (Some("a.feature"), true));
        for no in ["foo.string.|", "R.string.name.|", "val a = R|", "R::class.|", "val r = R.foo.|", "a.featureR.|"] {
            assert_eq!(at(no), None, "{no}");
        }
    }

    #[test]
    fn lists_types_then_names() {
        let all = [("string", "app_name"), ("string", "action_send"), ("color", "app_blue"), ("public", "x")];
        assert_eq!(listed(None, "", all.into_iter()), ["color", "string"]);
        assert_eq!(listed(Some("string"), "", all.into_iter()), ["action_send", "app_name"]);
        assert_eq!(listed(Some("string"), "ap", all.into_iter()), ["app_name"]);
        assert!(in_module("app/src/main/res/values/a.xml", "app"));
        assert!(!in_module("app/sub/src/main/res/values/a.xml", "app"));
        assert!(in_module("src/main/res/values/a.xml", ""));
        assert!(transitive_r("a=1\nandroid.nonTransitiveRClass = false\n"));
        assert!(!transitive_r("android.nonTransitiveRClass=true\n"));
    }

    #[test]
    fn reads_public_resources() {
        let got = public_names("<resources>\n  <public type=\"string\" name=\"ok\" id=\"0x1\"/>\n  <staging-public-group type=\"attr\" first-id=\"0x2\">\n    <public name=\"fancy\"/>\n  </staging-public-group>\n  <public type=\"style\" name=\"Theme.Light\"/>\n</resources>\n");
        assert_eq!(got.len(), 3);
        assert!(got.contains(&("attr".into(), "fancy".into())) && got.contains(&("style".into(), "Theme_Light".into())));
    }
}
