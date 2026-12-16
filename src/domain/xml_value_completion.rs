//! Completing an attribute's value in an Android XML file, as Android
//! Studio does from the SDK's `attrs.xml` (`AndroidDomUtil`,
//! `ResourceReferenceConverter`): an attribute's enum or flag values, `true`
//! and `false` for a boolean one, and resource references (`@string/…`) of
//! the types its format takes.

use std::collections::HashMap;
use std::ops::Range;
use std::sync::LazyLock;

use regex::Regex;

/// What `attrs.xml` says of one attribute.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AttrInfo {
    /// `string`, `color`, `dimension`, `reference`, `enum`…
    pub formats: Vec<String>,
    /// Its `<enum>` or `<flag>` names, in order.
    pub values: Vec<String>,
    /// The values are flags, combined with `|`.
    pub flags: bool,
}

/// The attributes `attrs.xml` declares, by name. An attribute is declared
/// once with its format and values, and named again (bare) in each
/// styleable that takes it; the first declaration that says something wins.
pub fn parse_attrs(xml: &str) -> HashMap<String, AttrInfo> {
    static ATTR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"<attr\s+name="([^"]+)"([^>]*?)(/?)>"#).unwrap());
    static FORMAT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"format="([^"]*)""#).unwrap());
    static VALUE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"<(enum|flag)\s+name="([^"]+)""#).unwrap());
    let mut attrs: HashMap<String, AttrInfo> = HashMap::new();
    for c in ATTR.captures_iter(xml) {
        let name = c[1].strip_prefix("android:").unwrap_or(&c[1]).to_owned();
        let mut info = AttrInfo::default();
        if let Some(f) = FORMAT.captures(&c[2]) {
            info.formats = f[1].split('|').map(|s| s.trim().to_owned()).filter(|s| !s.is_empty()).collect();
        }
        if c[3].is_empty() {
            let body_start = c.get(0).unwrap().end();
            let body = &xml[body_start..xml[body_start..].find("</attr>").map_or(xml.len(), |e| body_start + e)];
            for v in VALUE.captures_iter(body) {
                info.flags |= &v[1] == "flag";
                info.values.push(v[2].to_owned());
            }
            if !info.values.is_empty() {
                let kind = if info.flags { "flag" } else { "enum" };
                if !info.formats.iter().any(|f| f == kind) {
                    info.formats.push(kind.to_owned());
                }
            }
        }
        if info.formats.is_empty() && info.values.is_empty() {
            attrs.entry(name).or_default();
            continue;
        }
        let entry = attrs.entry(name).or_default();
        if entry.formats.is_empty() && entry.values.is_empty() {
            *entry = info;
        }
    }
    attrs
}

/// The resource types a reference in an attribute of `info`'s formats may
/// name, or `None` for any (a `reference`, or an attribute not known).
pub fn reference_kinds(info: Option<&AttrInfo>) -> Option<Vec<&'static str>> {
    let info = info.filter(|i| !i.formats.is_empty())?;
    let mut kinds = Vec::new();
    for format in &info.formats {
        let kind = match format.as_str() {
            "reference" => return None,
            "string" => "string",
            "color" => "color",
            "dimension" => "dimen",
            "boolean" => "bool",
            "integer" => "integer",
            "fraction" => "fraction",
            _ => continue,
        };
        if !kinds.contains(&kind) {
            kinds.push(kind);
        }
    }
    Some(kinds)
}

/// The caret in an attribute's quoted value.
#[derive(Debug, PartialEq, Eq)]
pub struct ValueSite {
    /// `android:orientation`.
    pub attribute: String,
    /// The value typed before the caret.
    pub typed: String,
    /// Where the value starts.
    pub start: usize,
}

impl ValueSite {
    /// The `android:` attribute's own name, else `None`.
    pub fn android_name(&self) -> Option<&str> {
        self.attribute.strip_prefix("android:")
    }
}

/// Characters a value being completed may hold.
fn is_value_char(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '_' | '.' | ':' | '/' | '@' | '?' | '+' | '-' | '|')
}

/// Where the caret at `offset` is when it is in an attribute's quoted
/// value (`android:text="@str|"`), on one line.
pub fn value_site(text: &str, offset: usize) -> Option<ValueSite> {
    let before = &text[..offset];
    let typed_len: usize = before.chars().rev().take_while(|&c| is_value_char(c)).map(char::len_utf8).sum();
    let start = offset - typed_len;
    let quote = before[..start].chars().next_back()?;
    if quote != '"' && quote != '\'' {
        return None;
    }
    let head = before[..start - 1].trim_end_matches([' ', '\t']);
    let head = head.strip_suffix('=')?.trim_end_matches([' ', '\t']);
    let name_len: usize = head.chars().rev().take_while(|&c| c.is_alphanumeric() || matches!(c, '_' | ':' | '-' | '.')).map(char::len_utf8).sum();
    if name_len == 0 {
        return None;
    }
    let attribute = &head[head.len() - name_len..];
    // In a start tag: a `<` comes before any `>` going back.
    let tag_head = &head[..head.len() - name_len];
    let lt = tag_head.rfind('<')?;
    if tag_head[lt..].contains('>') || tag_head[lt..].starts_with("<!") || tag_head[lt..].starts_with("</") {
        return None;
    }
    Some(ValueSite { attribute: attribute.to_owned(), typed: before[start..].to_owned(), start })
}

/// One completion: its text and the range it replaces, and the value of
/// the resource it names when there is one.
#[derive(Debug, PartialEq, Eq)]
pub struct Item {
    pub text: String,
    pub replace: Range<usize>,
    pub detail: Option<String>,
    /// How well it matches what was typed.
    pub score: i32,
}

/// The attribute's own values for the caret at `site`: an enum's or a
/// flag's names (after the last `|` for flags), or `true` and `false`.
pub fn own_values(site: &ValueSite, info: Option<&AttrInfo>, offset: usize) -> Vec<Item> {
    if site.typed.starts_with(['@', '?']) {
        return Vec::new();
    }
    let Some(info) = info else { return Vec::new() };
    let (word, start) = match site.typed.rfind('|') {
        Some(bar) if info.flags => (&site.typed[bar + 1..], site.start + bar + 1),
        _ => (site.typed.as_str(), site.start),
    };
    let mut names: Vec<&str> = info.values.iter().map(String::as_str).collect();
    if info.formats.iter().any(|f| f == "boolean") {
        names.extend(["true", "false"]);
    }
    let taken: Vec<&str> = if info.flags { site.typed.split('|').collect() } else { Vec::new() };
    names
        .into_iter()
        .filter(|n| !taken[..taken.len().saturating_sub(1)].contains(n))
        .filter_map(|n| {
            let score = super::completion::match_score(word, n)?;
            Some(Item { text: n.to_owned(), replace: start..offset, detail: None, score })
        })
        .collect()
}

/// References for the caret at `site` among `resources` (`kind`, `name`,
/// value), the project's or, after `@android:`, the framework's.
pub fn references<'a>(site: &ValueSite, kinds: Option<&[&str]>, framework: bool, resources: impl Iterator<Item = (&'a str, &'a str, Option<String>)>, offset: usize) -> Vec<Item> {
    let typed = site.typed.as_str();
    if !typed.starts_with('@') {
        return Vec::new();
    }
    let prefix = if framework { "@android:" } else { "@" };
    let declaring = typed.starts_with("@+");
    resources
        .filter(|(kind, _, _)| *kind != "styleable" && *kind != "attr" && kinds.is_none_or(|k| k.contains(kind)))
        .filter(|(kind, _, _)| !declaring || *kind == "id")
        .filter_map(|(kind, name, value)| {
            let text = if declaring { format!("@+id/{name}") } else { format!("{prefix}{kind}/{name}") };
            // A style's name is kept as `R` spells it (`Theme_App`).
            let score = if kind == "style" { super::completion::match_score(&typed.replace('.', "_"), &text)? } else { super::completion::match_score(typed, &text)? };
            Some(Item { text, replace: site.start..offset, detail: value, score })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const ATTRS: &str = r#"<resources>
    <declare-styleable name="Theme">
        <attr name="colorForeground" format="color" />
    </declare-styleable>
    <attr name="orientation">
        <enum name="horizontal" value="0" />
        <enum name="vertical" value="1" />
    </attr>
    <attr name="layout_width" format="dimension">
        <enum name="fill_parent" value="-1" />
        <enum name="match_parent" value="-1" />
        <enum name="wrap_content" value="-2" />
    </attr>
    <attr name="gravity">
        <flag name="top" value="0x30" />
        <flag name="bottom" value="0x50" />
        <flag name="center" value="0x11" />
    </attr>
    <declare-styleable name="TextView">
        <attr name="text" format="string" localization="suggested" />
        <attr name="gravity" />
        <attr name="textColor" format="reference|color" />
        <attr name="singleLine" format="boolean" />
    </declare-styleable>
    <declare-styleable name="View">
        <attr name="android:text" />
    </declare-styleable>
</resources>"#;

    #[test]
    fn reads_formats_and_values() {
        let attrs = parse_attrs(ATTRS);
        assert_eq!(attrs["orientation"], AttrInfo { formats: vec!["enum".into()], values: vec!["horizontal".into(), "vertical".into()], flags: false });
        assert_eq!(attrs["layout_width"].formats, vec!["dimension", "enum"]);
        assert_eq!(attrs["layout_width"].values, vec!["fill_parent", "match_parent", "wrap_content"]);
        // A bare mention later keeps the declaration's values.
        assert!(attrs["gravity"].flags);
        assert_eq!(attrs["gravity"].values.len(), 3);
        assert_eq!(attrs["text"].formats, vec!["string"]);
        assert_eq!(attrs["textColor"].formats, vec!["reference", "color"]);
        assert_eq!(reference_kinds(attrs.get("text")), Some(vec!["string"]));
        assert_eq!(reference_kinds(attrs.get("layout_width")), Some(vec!["dimen"]));
        assert_eq!(reference_kinds(attrs.get("textColor")), None);
        assert_eq!(reference_kinds(attrs.get("orientation")), Some(vec![]));
        assert_eq!(reference_kinds(None), None);
    }

    fn site(text: &str) -> (Option<ValueSite>, usize) {
        // The last `|` marks the caret (a flag value holds others).
        let offset = text.rfind('|').unwrap();
        let text = format!("{}{}", &text[..offset], &text[offset + 1..]);
        (value_site(&text, offset), offset)
    }

    #[test]
    fn finds_the_value_the_caret_is_in() {
        let (s, _) = site("<LinearLayout android:orientation=\"|\"");
        assert_eq!(s, Some(ValueSite { attribute: "android:orientation".into(), typed: String::new(), start: 35 }));
        let (s, _) = site("<TextView\n    android:text=\"@str|\" />");
        assert_eq!(s.as_ref().map(|s| (s.attribute.as_str(), s.typed.as_str(), s.android_name())), Some(("android:text", "@str", Some("text"))));
        let (s, _) = site("<View app:layout_constraintTop_toBottomOf = '@id/a|'");
        assert_eq!(s.map(|s| s.attribute), Some("app:layout_constraintTop_toBottomOf".into()));
        // Not a value: text, a value with spaces before the caret, an end
        // tag, a comment.
        assert_eq!(site("<a>x=\"|</a>").0, None);
        assert_eq!(site("<a x=\"a b|\"").0, None);
        assert_eq!(site("<a></a x=\"|\">").0, None);
        assert_eq!(site("<!-- a x=\"|\" -->").0, None);
        assert_eq!(site("<a x|").0, None);
    }

    fn texts(items: &[Item]) -> Vec<&str> {
        items.iter().map(|i| i.text.as_str()).collect()
    }

    #[test]
    fn completes_an_attributes_own_values() {
        let attrs = parse_attrs(ATTRS);
        let own = |text: &str, attr: &str| {
            let (s, offset) = site(text);
            own_values(&s.unwrap(), attrs.get(attr), offset)
        };
        assert_eq!(texts(&own("<a android:orientation=\"|\"", "orientation")), vec!["horizontal", "vertical"]);
        assert_eq!(texts(&own("<a android:orientation=\"v|\"", "orientation")), vec!["vertical"]);
        assert_eq!(texts(&own("<a android:layout_width=\"w|\"", "layout_width")), vec!["wrap_content"]);
        assert_eq!(texts(&own("<a android:singleLine=\"|\"", "singleLine")), vec!["true", "false"]);
        // Flags go on after `|`, without the ones already there.
        let items = own("<a android:gravity=\"top|b|\"", "gravity");
        assert_eq!(texts(&items), vec!["bottom"]);
        assert_eq!(items[0].replace, 24..25);
        assert_eq!(texts(&own("<a android:gravity=\"top||\"", "gravity")), vec!["bottom", "center"]);
        // A reference has no own values.
        assert!(own("<a android:orientation=\"@|\"", "orientation").is_empty());
    }

    #[test]
    fn completes_references_of_the_attributes_types() {
        let resources = [
            ("string", "app_name", Some("My App".to_owned())),
            ("string", "title", None),
            ("color", "primary", Some("#6200EE".to_owned())),
            ("dimen", "margin", Some("16dp".to_owned())),
            ("id", "button", None),
            ("styleable", "MyView", None),
        ];
        let refs = |text: &str, kinds: Option<&[&str]>| {
            let (s, offset) = site(text);
            let mut items = references(&s.unwrap(), kinds, false, resources.iter().map(|(k, n, v)| (*k, *n, v.clone())), offset);
            items.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| a.text.cmp(&b.text)));
            items
        };
        // Shorter names first, as IntelliJ's prefix matcher ranks them.
        assert_eq!(texts(&refs("<a android:text=\"@|\"", Some(&["string"]))), vec!["@string/title", "@string/app_name"]);
        let items = refs("<a android:text=\"@string/a|\"", Some(&["string"]));
        assert_eq!(texts(&items), vec!["@string/app_name"]);
        assert_eq!(items[0].detail.as_deref(), Some("My App"));
        assert_eq!(items[0].replace, 17..26);
        // Any type for a reference; never a styleable.
        assert_eq!(texts(&refs("<a android:src=\"@|\"", None)).len(), 5);
        assert_eq!(texts(&refs("<a android:src=\"@c|\"", None)), vec!["@color/primary"]);
        // `@+id/` declares an id.
        assert_eq!(texts(&refs("<a android:id=\"@+|\"", None)), vec!["@+id/button"]);
        // No `@`, no references.
        assert!(refs("<a android:text=\"a|\"", None).is_empty());
    }

    #[test]
    fn completes_framework_references() {
        let (s, offset) = site("<a android:textColor=\"@android:color/w|\"");
        let items = references(&s.unwrap(), None, true, [("color", "white", None), ("color", "black", None)].into_iter(), offset);
        assert_eq!(texts(&items), vec!["@android:color/white"]);
    }
}
