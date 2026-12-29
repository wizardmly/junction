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
    /// The comment right before its `<attr>`: what it does.
    pub doc: Option<String>,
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
        let doc = comment_before(&xml[..c.get(0).unwrap().start()]);
        if let Some(doc) = &doc {
            attrs.entry(name.clone()).or_default().doc.get_or_insert_with(|| doc.clone());
        }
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
            // The definition's own comment first.
            info.doc = doc.or_else(|| entry.doc.take());
            *entry = info;
        }
    }
    attrs
}

/// The text of the XML comment `before` ends with (blanks aside), its
/// whitespace collapsed.
fn comment_before(before: &str) -> Option<String> {
    let before = before.trim_end();
    let body = before.strip_suffix("-->")?;
    let start = body.rfind("<!--")?;
    let text = body[start + 4..].split_whitespace().collect::<Vec<_>>().join(" ");
    (!text.is_empty()).then_some(text)
}

/// The attribute name the caret at `offset` is on in a start tag
/// (`android:layout_wi|dth="…"`), and its range.
pub fn attribute_name_at(text: &str, offset: usize) -> Option<(String, Range<usize>)> {
    let start = offset - text[..offset].chars().rev().take_while(|&c| is_name_char(c)).map(char::len_utf8).sum::<usize>();
    let end = offset + text[offset..].chars().take_while(|&c| is_name_char(c)).map(char::len_utf8).sum::<usize>();
    if start == end || !text[end..].trim_start_matches([' ', '\t']).starts_with('=') {
        return None;
    }
    // After blanks in a start tag: the same test as completing a name.
    let site = name_site(text, end)?;
    (site.start == start).then(|| (text[start..end].to_owned(), start..end))
}

/// The attribute and the enum or flag name the caret at `offset` is on in
/// a value (`top|bot|tom` gives `bottom`).
pub fn value_word_at(text: &str, offset: usize) -> Option<(String, String)> {
    let site = value_site(text, offset)?;
    let start = site.typed.rfind('|').map_or(site.start, |bar| site.start + bar + 1);
    let end = offset + text[offset..].find(['"', '\'', '|', '\n']).unwrap_or(text.len() - offset);
    let word = text[start..end].trim();
    (!word.is_empty() && word.chars().all(|c| c.is_alphanumeric() || c == '_')).then(|| (site.attribute, word.to_owned()))
}

/// An `<attr>` line that defines the attribute (a format, or values
/// inside), not one that only names it in a styleable.
pub fn is_attr_definition(line: &str) -> bool {
    line.contains("format=") || !line.trim_end().ends_with("/>")
}

/// Where the `<enum>` or `<flag>` named `value` of the attribute defined
/// at `line` of `xml` is: its 0-based line and the column of its name.
pub fn enum_value_position(xml: &str, line: usize, value: &str) -> Option<(u32, u32)> {
    let needle = format!("name=\"{value}\"");
    for (i, l) in xml.lines().enumerate().skip(line + 1) {
        if l.contains("</attr>") || l.contains("<attr ") {
            return None;
        }
        if l.contains("<enum") || l.contains("<flag") {
            if let Some(at) = l.find(&needle) {
                return Some((i as u32, (at + 6) as u32));
            }
        }
    }
    None
}

/// Quick Documentation for an attribute of `info` named `name`, as
/// Android Studio shows it: the name, its description, its formats and
/// its values.
pub fn attribute_doc(name: &str, info: &AttrInfo) -> String {
    let mut out = format!("**{name}**");
    if let Some(doc) = &info.doc {
        out.push_str(&format!("\n\n{doc}"));
    }
    if !info.formats.is_empty() {
        out.push_str(&format!("\n\nFormats: {}", info.formats.join(", ")));
    }
    if !info.values.is_empty() {
        out.push_str(&format!("\n\nValues: {}", info.values.join(", ")));
    }
    out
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
            // `fill_parent` is deprecated for `match_parent`: after it.
            let score = super::completion::match_score(word, n)? - i32::from(n == "fill_parent") * 100;
            Some(Item { text: n.to_owned(), replace: start..offset, detail: None, score })
        })
        .collect()
}

/// References for the caret at `site` among `resources` (`kind`, `name`,
/// value), the project's or, after `@android:`, the framework's.
pub fn references<'a>(site: &ValueSite, kinds: Option<&[&str]>, framework: bool, resources: impl Iterator<Item = (&'a str, &'a str, Option<String>)>, offset: usize) -> Vec<Item> {
    let typed = site.typed.as_str();
    // An empty value lists the project's resources of the attribute's
    // types, as Android Studio does right after `android:text="`.
    let empty = typed.is_empty() && !framework && kinds.is_some_and(|k| !k.is_empty());
    if !typed.starts_with('@') && !empty {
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

/// Theme attributes for a value typed from `?` (AS's
/// `ResourceReferenceConverter`): the project's `attrs` as `?attr/name`,
/// the framework's as `?android:attr/name`, only those whose format fits
/// the attribute's (`info`): a format in common, `reference`, or none
/// known. `?colorP` matches by the name alone.
pub fn theme_attributes(site: &ValueSite, info: Option<&AttrInfo>, project: &[(String, AttrInfo)], framework: &HashMap<String, AttrInfo>, offset: usize) -> Vec<Item> {
    let typed = site.typed.as_str();
    if !typed.starts_with('?') {
        return Vec::new();
    }
    let want: &[String] = info.map_or(&[], |i| &i.formats);
    let fits = |have: &AttrInfo| want.is_empty() || have.formats.is_empty() || have.formats.iter().any(|f| f == "reference" || want.contains(f));
    // What was typed of the name itself, past `?android:attr/`.
    let name_typed = typed.rsplit(['?', ':', '/']).next().unwrap_or_default();
    let only_framework = typed.starts_with("?android:");
    let only_project = typed.starts_with("?attr/");
    let score = |text: &str, name: &str| super::completion::match_score(typed, text).or_else(|| super::completion::match_score(name_typed, name).map(|s| s - 1));
    let mut out = Vec::new();
    if !only_framework {
        let mut seen = std::collections::HashSet::new();
        for (name, have) in project {
            if !seen.insert(name) || !fits(have) {
                continue;
            }
            let text = format!("?attr/{name}");
            if let Some(score) = score(&text, name) {
                out.push(Item { text, replace: site.start..offset, detail: None, score });
            }
        }
    }
    if !only_project {
        for (name, have) in framework {
            if !fits(have) {
                continue;
            }
            let text = format!("?android:attr/{name}");
            if let Some(score) = score(&text, name) {
                out.push(Item { text, replace: site.start..offset, detail: None, score });
            }
        }
    }
    out
}

/// The attributes each `<declare-styleable>` of `attrs.xml` takes, by the
/// styleable's name (`TextView`, `LinearLayout_Layout`), in order.
pub fn parse_styleables(xml: &str) -> HashMap<String, Vec<String>> {
    static STYLEABLE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"<declare-styleable\s+name="([^"]+)"[^>]*>"#).unwrap());
    static ATTR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"<attr\s+name="([^"]+)""#).unwrap());
    let mut out = HashMap::new();
    for c in STYLEABLE.captures_iter(xml) {
        let start = c.get(0).unwrap().end();
        let end = xml[start..].find("</declare-styleable>").map_or(xml.len(), |e| start + e);
        let names: Vec<String> = ATTR.captures_iter(&xml[start..end]).map(|a| a[1].strip_prefix("android:").unwrap_or(&a[1]).to_owned()).collect();
        out.insert(c[1].to_owned(), names);
    }
    out
}

/// The superclass of a framework view or layout (`android.widget`,
/// `android.view`), for the styleables a tag takes.
fn framework_superclass(class: &str) -> Option<&'static str> {
    Some(match class {
        "TextView" | "ImageView" | "ProgressBar" | "SurfaceView" | "TextureView" | "Space" | "ViewStub" | "ViewGroup" | "AnalogClock" => "View",
        "Button" | "EditText" | "CheckedTextView" | "Chronometer" | "TextClock" | "DigitalClock" => "TextView",
        "CompoundButton" => "Button",
        "CheckBox" | "RadioButton" | "Switch" | "ToggleButton" => "CompoundButton",
        "AutoCompleteTextView" | "ExtractEditText" => "EditText",
        "MultiAutoCompleteTextView" => "AutoCompleteTextView",
        "ImageButton" | "QuickContactBadge" => "ImageView",
        "AbsSeekBar" => "ProgressBar",
        "SeekBar" | "RatingBar" => "AbsSeekBar",
        "VideoView" | "GLSurfaceView" => "SurfaceView",
        "LinearLayout" | "FrameLayout" | "RelativeLayout" | "GridLayout" | "AdapterView" | "Toolbar" | "AbsoluteLayout" | "SlidingDrawer" => "ViewGroup",
        "TableLayout" | "TableRow" | "RadioGroup" | "NumberPicker" | "SearchView" | "ZoomControls" => "LinearLayout",
        "ScrollView" | "HorizontalScrollView" | "ViewAnimator" | "CalendarView" | "DatePicker" | "TimePicker" | "MediaController" | "TabHost" => "FrameLayout",
        "ViewFlipper" | "ViewSwitcher" => "ViewAnimator",
        "TextSwitcher" | "ImageSwitcher" => "ViewSwitcher",
        "AbsListView" | "AbsSpinner" => "AdapterView",
        "ListView" | "GridView" => "AbsListView",
        "ExpandableListView" => "ListView",
        "Spinner" | "Gallery" => "AbsSpinner",
        "WebView" => "AbsoluteLayout",
        "TabWidget" => "LinearLayout",
        _ => return None,
    })
}

/// A class and its superclasses, nearest first, as far as the framework's
/// views are known; a class not known (a custom or library view) is a
/// `View`.
fn class_chain(tag: &str) -> Vec<String> {
    let mut chain = vec![tag.to_owned()];
    let mut class = tag;
    while let Some(parent) = framework_superclass(class) {
        chain.push(parent.to_owned());
        class = parent;
    }
    if chain.last().map(String::as_str) != Some("View") {
        chain.push("View".to_owned());
    }
    chain
}

/// The caret on an attribute's name in a start tag.
#[derive(Debug, PartialEq, Eq)]
pub struct NameSite {
    /// The name typed before the caret.
    pub typed: String,
    pub start: usize,
    /// The tag (`TextView`) and the tag it is in, if any.
    pub tag: String,
    pub parent: Option<String>,
    /// The attributes the tag has already.
    pub present: Vec<String>,
    /// An `=` follows the caret's name already.
    pub has_value: bool,
    /// Something other than a blank, `/` or `>` follows the caret, so an
    /// inserted `name=""` needs a space after it (IntelliJ's
    /// `XmlAttributeInsertHandler`).
    pub space_after: bool,
}

/// The element the tag starting at `lt` is in: the innermost one open
/// before it.
pub fn parent_element(text: &str, lt: usize) -> Option<String> {
    static TAG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"<!--(?s:.*?)-->|<(/?)([\w:.-]+)(?:"[^"]*"|'[^']*'|[^>"'])*?(/?)>"#).unwrap());
    let mut open: Vec<&str> = Vec::new();
    for c in TAG.captures_iter(&text[..lt]) {
        let (Some(slash), Some(name), Some(empty)) = (c.get(1), c.get(2), c.get(3)) else { continue };
        if !slash.as_str().is_empty() {
            if let Some(k) = open.iter().rposition(|n| *n == name.as_str()) {
                open.truncate(k);
            }
        } else if empty.as_str().is_empty() {
            open.push(name.as_str());
        }
    }
    open.last().map(|p| (*p).to_owned())
}

/// The name of the start tag the position `at` is in.
pub fn tag_of(text: &str, at: usize) -> Option<String> {
    let head = &text[text[..at].rfind('<')? + 1..at];
    let name: String = head.chars().take_while(|&c| c.is_alphanumeric() || matches!(c, '_' | ':' | '-' | '.')).collect();
    (!name.is_empty()).then_some(name)
}

/// Where the caret at `offset` is when it starts or types an attribute's
/// name in a start tag (`<TextView andr|`), after blanks.
pub fn name_site(text: &str, offset: usize) -> Option<NameSite> {
    static ATTR_NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"([\w:.-]+)\s*=\s*(?:"[^"]*"|'[^']*')"#).unwrap());
    let before = &text[..offset];
    let typed_len: usize = before.chars().rev().take_while(|&c| c.is_alphanumeric() || matches!(c, '_' | ':' | '-' | '.')).map(char::len_utf8).sum();
    let start = offset - typed_len;
    if !before[..start].ends_with(|c: char| c.is_whitespace()) {
        return None;
    }
    let lt = before[..start].rfind('<')?;
    let head = &text[lt..start];
    if head.starts_with("</") || head.starts_with("<!") || head.starts_with("<?") {
        return None;
    }
    // Outside quotes, and no `>` closed the tag before the caret.
    let mut quote = None;
    for c in head.chars() {
        match quote {
            Some(q) if c == q => quote = None,
            Some(_) => {}
            None if c == '"' || c == '\'' => quote = Some(c),
            None if c == '>' => return None,
            None => {}
        }
    }
    if quote.is_some() {
        return None;
    }
    let tag_len = head[1..].chars().take_while(|&c| c.is_alphanumeric() || matches!(c, '_' | ':' | '-' | '.')).map(char::len_utf8).sum::<usize>();
    let tag = head[1..1 + tag_len].to_owned();
    if tag.is_empty() {
        return None;
    }
    // The whole tag, for the attributes it has.
    let tag_end = text[start..].find(['>', '<']).map_or(text.len(), |e| start + e);
    let present: Vec<String> = ATTR_NAME.captures_iter(&text[lt..tag_end]).map(|c| c[1].to_owned()).collect();
    let rest = &text[offset..];
    let name_rest = rest.chars().take_while(|&c| c.is_alphanumeric() || matches!(c, '_' | ':' | '-' | '.')).map(char::len_utf8).sum::<usize>();
    let has_value = rest[name_rest..].trim_start_matches([' ', '\t']).starts_with('=');
    let space_after = rest.chars().next().is_some_and(|c| !(c.is_whitespace() || c == '/' || c == '>'));
    let parent = parent_element(text, lt);
    Some(NameSite { typed: before[start..].to_owned(), start, tag, parent, present, has_value, space_after })
}

/// The `android:` attributes the tag at `site` takes: its class's and its
/// superclasses' styleables, then the layout params of the element it is
/// in (`LinearLayout_Layout`, `ViewGroup_MarginLayout`, `ViewGroup_Layout`).
/// Each item is the name and, when no `=` follows, a snippet that adds the
/// quotes with the caret between them.
pub fn attribute_names(site: &NameSite, styleables: &HashMap<String, Vec<String>>, offset: usize) -> Vec<(Item, String)> {
    let simple = |name: &str| name.rsplit('.').next().unwrap_or(name).to_owned();
    let mut groups: Vec<String> = class_chain(&simple(&site.tag));
    if let Some(parent) = &site.parent {
        groups.extend(class_chain(&simple(parent)).into_iter().map(|c| format!("{c}_Layout")));
    }
    groups.extend(["ViewGroup_MarginLayout".to_owned(), "ViewGroup_Layout".to_owned()]);
    named_attributes(site, &groups, styleables, "android", offset)
}

/// The project's attributes for the tag at `site` (`app:barWidth`): those
/// of the styleables named like its class and the classes it extends
/// (`chain`, nearest first), then the layout params of the element it is
/// in (`{parent}_Layout` along `parent_chain`), with the file's res-auto
/// `prefix`.
pub fn app_attribute_names(site: &NameSite, chain: &[String], parent_chain: &[String], styleables: &HashMap<String, Vec<String>>, prefix: &str, offset: usize) -> Vec<(Item, String)> {
    let groups: Vec<String> = chain.iter().cloned().chain(parent_chain.iter().map(|c| format!("{c}_Layout"))).collect();
    named_attributes(site, &groups, styleables, prefix, offset)
}

/// The attributes of `groups`' styleables, each once, as `prefix:name`,
/// matched by the full or the local name.
pub(crate) fn named_attributes(site: &NameSite, groups: &[String], styleables: &HashMap<String, Vec<String>>, prefix: &str, offset: usize) -> Vec<(Item, String)> {
    let mut seen: Vec<&str> = Vec::new();
    let mut out = Vec::new();
    for group in groups {
        for attr in styleables.get(group).into_iter().flatten() {
            let full = format!("{prefix}:{attr}");
            if seen.contains(&attr.as_str()) || site.present.contains(&full) {
                continue;
            }
            seen.push(attr);
            let typed = site.typed.as_str();
            let score = super::completion::match_score(typed, &full).or_else(|| super::completion::match_score(typed, attr).map(|s| s - 1));
            let Some(score) = score else { continue };
            let snippet = match (site.has_value, site.space_after) {
                (true, _) => full.clone(),
                (false, false) => format!("{full}=\"$0\""),
                (false, true) => format!("{full}=\"$0\" "),
            };
            out.push((Item { text: full, replace: site.start..offset, detail: None, score }, snippet));
        }
    }
    out
}

/// The namespace URI of the project's own attributes.
pub const RES_AUTO: &str = "http://schemas.android.com/apk/res-auto";

/// The prefix the file declares for [`RES_AUTO`], if any.
pub fn res_auto_prefix(text: &str) -> Option<String> {
    static XMLNS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"xmlns:([\w.-]+)\s*=\s*["']http://schemas\.android\.com/apk/res-auto["']"#).unwrap());
    XMLNS.captures(text).map(|c| c[1].to_owned())
}

/// Where and what to insert to declare `xmlns:{prefix}` for [`RES_AUTO`]
/// on the root tag: after its last `xmlns:` attribute (else its name), on
/// a line of its own when the tag is wrapped, as Android Studio adds it.
pub fn xmlns_insertion(text: &str, prefix: &str) -> Option<(usize, String)> {
    namespace_insertion(text, prefix, RES_AUTO)
}

/// Where and what to insert to declare `xmlns:{prefix}` for `uri` on the
/// root tag, placed as [`xmlns_insertion`] places it.
pub fn namespace_insertion(text: &str, prefix: &str, uri: &str) -> Option<(usize, String)> {
    static ROOT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"<([\w:.-]+)(?:"[^"]*"|'[^']*'|[^>"'])*>"#).unwrap());
    static XMLNS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"xmlns(?::[\w.-]+)?\s*=\s*(?:"[^"]*"|'[^']*')"#).unwrap());
    // Past the declaration, comments and a doctype.
    let mut at = 0;
    let root = loop {
        at += text[at..].find('<')?;
        let rest = &text[at..];
        if rest.starts_with("<!--") {
            at += rest.find("-->")? + 3;
        } else if rest.starts_with("<?") || rest.starts_with("<!") {
            at += rest.find('>')? + 1;
        } else {
            break ROOT.find_at(text, at).filter(|m| m.start() == at)?;
        }
    };
    let tag = &text[root.range()];
    let name_end = root.start() + 1 + tag[1..].find(|c: char| c.is_whitespace() || c == '>' || c == '/').unwrap_or(tag.len() - 1);
    let at = XMLNS.find_iter(tag).last().map_or(name_end, |m| root.start() + m.end());
    let decl = format!("xmlns:{prefix}=\"{uri}\"");
    // A tag wrapped one attribute a line (Android's layout style) gets
    // it on a line of its own, indented as its other attributes.
    match tag.find('\n') {
        Some(nl) => {
            let indent: String = tag[nl + 1..].chars().take_while(|&c| c == ' ' || c == '\t').collect();
            Some((at, format!("\n{indent}{decl}")))
        }
        None => Some((at, format!(" {decl}"))),
    }
}

/// The caret typing a tag's name after `<` (`<Tex|`).
#[derive(Debug, PartialEq, Eq)]
pub struct TagSite {
    pub typed: String,
    pub start: usize,
    /// Nothing but blanks follows the name before the next tag or the end
    /// of the file: the tag is still to be written, and its required
    /// attributes go in (IntelliJ's `insertIncompleteTag`).
    pub incomplete: bool,
    /// The indent of the line the `<` is on.
    pub indent: String,
}

fn is_name_char(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '_' | ':' | '-' | '.')
}

/// Where the caret at `offset` types a start tag's name.
pub fn tag_site(text: &str, offset: usize) -> Option<TagSite> {
    let before = &text[..offset];
    let typed_len: usize = before.chars().rev().take_while(|&c| is_name_char(c)).map(char::len_utf8).sum();
    let start = offset - typed_len;
    if !before[..start].ends_with('<') {
        return None;
    }
    let rest = &text[offset..];
    let name_rest: usize = rest.chars().take_while(|&c| is_name_char(c)).map(char::len_utf8).sum();
    let after = rest[name_rest..].trim_start();
    let incomplete = after.is_empty() || after.starts_with('<');
    let line_start = before[..start].rfind('\n').map_or(0, |i| i + 1);
    let indent = text[line_start..].chars().take_while(|&c| c == ' ' || c == '\t').collect();
    Some(TagSite { typed: before[start..].to_owned(), start, incomplete, indent })
}

/// The framework views a layout can name, without the abstract ones.
pub fn framework_views() -> Vec<&'static str> {
    const ABSTRACT: [&str; 6] = ["ViewGroup", "AdapterView", "AbsListView", "AbsSpinner", "AbsSeekBar", "CompoundButton"];
    const VIEWS: [&str; 62] = [
        "View", "TextView", "ImageView", "ProgressBar", "SurfaceView", "TextureView", "Space", "ViewStub", "ViewGroup", "AnalogClock", "Button", "EditText", "CheckedTextView",
        "Chronometer", "TextClock", "DigitalClock", "CompoundButton", "CheckBox", "RadioButton", "Switch", "ToggleButton", "AutoCompleteTextView", "ExtractEditText",
        "MultiAutoCompleteTextView", "ImageButton", "QuickContactBadge", "AbsSeekBar", "SeekBar", "RatingBar", "VideoView", "GLSurfaceView", "LinearLayout", "FrameLayout",
        "RelativeLayout", "GridLayout", "AdapterView", "Toolbar", "AbsoluteLayout", "SlidingDrawer", "TableLayout", "TableRow", "RadioGroup", "NumberPicker", "SearchView",
        "ZoomControls", "ScrollView", "HorizontalScrollView", "ViewAnimator", "CalendarView", "DatePicker", "TimePicker", "MediaController", "TabHost", "ViewFlipper",
        "ViewSwitcher", "TextSwitcher", "ImageSwitcher", "AbsListView", "AbsSpinner", "ListView", "GridView", "ExpandableListView",
    ];
    VIEWS.into_iter().chain(["Spinner", "Gallery", "WebView", "TabWidget"]).filter(|v| !ABSTRACT.contains(v)).collect()
}

/// What goes after a completed tag's name while the tag is unfinished:
/// its required attributes, each on its own line as Android Studio's
/// layout style wraps them, and the empty values to fill in, in order.
#[derive(Debug, PartialEq, Eq)]
pub struct TagTail {
    pub text: String,
    pub values: Vec<Range<usize>>,
}

fn tag_tail(name: &str, site: &TagSite, unit: &str) -> Option<TagTail> {
    let attributes: &[&str] = match name {
        "include" => &["layout"],
        "merge" | "requestFocus" => return None,
        _ => &["android:layout_width", "android:layout_height"],
    };
    let mut text = String::new();
    let mut values = Vec::new();
    for attribute in attributes {
        text.push_str(&format!("\n{}{unit}{attribute}=\"", site.indent));
        values.push(text.len()..text.len());
        text.push('"');
    }
    Some(TagTail { text, values })
}

/// The tags a layout can have at `site`: the framework's views, the
/// special tags, and `views` (the project's, qualified), with the tail to
/// add after each while the tag is unfinished. A qualified name matches
/// by its simple name too.
pub fn tag_names(site: &TagSite, views: &[String], unit: &str, offset: usize) -> Vec<(Item, Option<TagTail>)> {
    let typed = site.typed.as_str();
    let names = framework_views().into_iter().map(str::to_owned).chain(["include", "merge", "fragment", "requestFocus"].map(str::to_owned)).chain(views.iter().cloned());
    let mut out: Vec<(Item, Option<TagTail>)> = Vec::new();
    for name in names {
        if out.iter().any(|(i, _)| i.text == name) {
            continue;
        }
        let simple = name.rsplit('.').next().unwrap_or(&name);
        let score = super::completion::match_score(typed, &name).or_else(|| super::completion::match_score(typed, simple).map(|s| s - 1));
        let Some(score) = score else { continue };
        let tail = site.incomplete.then(|| tag_tail(&name, site, unit)).flatten();
        out.push((Item { text: name, replace: site.start..offset, detail: None, score }, tail));
    }
    out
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
        assert_eq!(attrs["orientation"], AttrInfo { formats: vec!["enum".into()], values: vec!["horizontal".into(), "vertical".into()], flags: false, doc: None });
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
        // The deprecated `fill_parent` comes last.
        let mut items = own("<a android:layout_width=\"|\"", "layout_width");
        items.sort_by_key(|i| std::cmp::Reverse(i.score));
        assert_eq!(texts(&items), vec!["match_parent", "wrap_content", "fill_parent"]);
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
        // An empty value lists the attribute's types, when it has some.
        assert_eq!(texts(&refs("<a android:text=\"|\"", Some(&["string"]))), vec!["@string/app_name", "@string/title"]);
        assert!(refs("<a android:src=\"|\"", None).is_empty());
        assert!(refs("<a android:orientation=\"|\"", Some(&[])).is_empty());
    }

    #[test]
    fn documents_an_attribute() {
        let attrs = parse_attrs(r#"<resources>
    <!-- Specifies the basic width
         of the view. -->
    <attr name="layout_width" format="dimension">
        <!-- As big as its parent. -->
        <enum name="match_parent" value="-1" />
        <enum name="wrap_content" value="-2" />
    </attr>
    <declare-styleable name="View">
        <!-- Supply an identifier name for this view. -->
        <attr name="id" format="reference" />
    </declare-styleable>
    <declare-styleable name="TextView">
        <!-- Not this one: id's own comment came first. -->
        <attr name="android:id" />
    </declare-styleable>
    <declare-styleable name="Theme">
        <!-- The theme's text color. -->
        <attr name="textColor" />
    </declare-styleable>
    <!-- Color of text. -->
    <attr name="textColor" format="color" />
</resources>"#);
        // The definition's comment over a mention's.
        assert_eq!(attrs["textColor"].doc.as_deref(), Some("Color of text."));
        assert_eq!(attrs["layout_width"].doc.as_deref(), Some("Specifies the basic width of the view."));
        assert_eq!(attrs["id"].doc.as_deref(), Some("Supply an identifier name for this view."));
        assert_eq!(attribute_doc("android:layout_width", &attrs["layout_width"]), "**android:layout_width**\n\nSpecifies the basic width of the view.\n\nFormats: dimension, enum\n\nValues: match_parent, wrap_content");
        let text = "<View\n    android:layout_width=\"1dp\" />";
        let at = text.find("width").unwrap();
        assert_eq!(attribute_name_at(text, at), Some(("android:layout_width".to_owned(), 10..30)));
        // Not on a value, a tag's name or text.
        assert_eq!(attribute_name_at(text, text.find("1dp").unwrap()), None);
        assert_eq!(attribute_name_at(text, 2), None);
        assert_eq!(attribute_name_at("<a>b=1", 4), None);
    }

    #[test]
    fn finds_an_attributes_definition_and_values() {
        let text = "<a android:gravity=\"top|bottom\" />";
        assert_eq!(value_word_at(text, text.find("tom").unwrap()), Some(("android:gravity".to_owned(), "bottom".to_owned())));
        assert_eq!(value_word_at(text, text.find("top").unwrap()), Some(("android:gravity".to_owned(), "top".to_owned())));
        assert_eq!(value_word_at("<a android:text=\"@string/x\"", 20), None);
        assert!(is_attr_definition("    <attr name=\"layout_width\" format=\"dimension\">"));
        assert!(is_attr_definition("    <attr name=\"orientation\">"));
        assert!(!is_attr_definition("        <attr name=\"orientation\" />"));
        let xml = "<attr name=\"gravity\">\n    <flag name=\"top\" value=\"0x30\" />\n    <flag name=\"bottom\" value=\"0x50\" />\n</attr>\n<attr name=\"x\">\n    <enum name=\"left\" value=\"0\" />\n</attr>";
        assert_eq!(enum_value_position(xml, 0, "bottom"), Some((2, 16)));
        // Not past its own `</attr>`.
        assert_eq!(enum_value_position(xml, 0, "left"), None);
    }

    #[test]
    fn completes_theme_attributes() {
        let framework = parse_attrs(ATTRS);
        let items = |text: &str, attr: Option<&str>| {
            let (s, offset) = site(text);
            let info = attr.and_then(|a| framework.get(a));
            let color = AttrInfo { formats: vec!["color".to_owned()], ..Default::default() };
            let project = [("colorAccent", color.clone()), ("colorPrimary", color.clone()), ("colorPrimary", color), ("barWidth", AttrInfo { formats: vec!["dimension".to_owned()], ..Default::default() })].map(|(n, i)| (n.to_owned(), i));
            let mut items = theme_attributes(&s.unwrap(), info, &project, &framework, offset);
            items.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| a.text.cmp(&b.text)));
            items.into_iter().map(|i| i.text).collect::<Vec<_>>()
        };
        // The project's once each; the framework's after `?android:`.
        assert_eq!(items("<a android:textColor=\"?attr/|\"", None), vec!["?attr/barWidth", "?attr/colorAccent", "?attr/colorPrimary"]);
        assert_eq!(items("<a android:textColor=\"?attr/|\"", Some("textColor")), vec!["?attr/colorAccent", "?attr/colorPrimary"]);
        assert_eq!(items("<a android:textColor=\"?colorP|\"", None), vec!["?attr/colorPrimary"]);
        assert_eq!(items("<a android:textColor=\"?android:attr/colorF|\"", None), vec!["?android:attr/colorForeground"]);
        // By format: a color fits a color, not a dimension.
        let colors = items("<a android:background=\"?android:|\"", Some("textColor"));
        assert!(colors.contains(&"?android:attr/colorForeground".to_owned()));
        assert!(!colors.contains(&"?android:attr/layout_width".to_owned()));
        // Only from `?`.
        assert!(items("<a android:textColor=\"@|\"", None).is_empty());
    }

    #[test]
    fn completes_framework_references() {
        let (s, offset) = site("<a android:textColor=\"@android:color/w|\"");
        let items = references(&s.unwrap(), None, true, [("color", "white", None), ("color", "black", None)].into_iter(), offset);
        assert_eq!(texts(&items), vec!["@android:color/white"]);
    }
}

#[cfg(test)]
mod name_tests {
    use super::*;

    const ATTRS: &str = r#"<resources>
    <declare-styleable name="View">
        <attr name="id" format="reference" />
        <attr name="background" format="reference|color" />
    </declare-styleable>
    <declare-styleable name="TextView">
        <attr name="text" format="string" />
        <attr name="textColor" />
    </declare-styleable>
    <declare-styleable name="LinearLayout">
        <attr name="orientation" />
    </declare-styleable>
    <declare-styleable name="ViewGroup_Layout">
        <attr name="layout_width" format="dimension" />
        <attr name="layout_height" format="dimension" />
    </declare-styleable>
    <declare-styleable name="ViewGroup_MarginLayout">
        <attr name="layout_margin" format="dimension" />
    </declare-styleable>
    <declare-styleable name="LinearLayout_Layout">
        <attr name="layout_weight" format="float" />
    </declare-styleable>
</resources>"#;

    fn names(text: &str) -> Vec<String> {
        let offset = text.find('|').unwrap();
        let text = text.replacen('|', "", 1);
        let site = name_site(&text, offset).unwrap();
        let mut items = attribute_names(&site, &parse_styleables(ATTRS), offset);
        items.sort_by(|a, b| b.0.score.cmp(&a.0.score).then_with(|| a.0.text.cmp(&b.0.text)));
        items.into_iter().map(|(i, _)| i.text).collect()
    }

    #[test]
    fn reads_styleables() {
        let s = parse_styleables(ATTRS);
        assert_eq!(s["TextView"], vec!["text", "textColor"]);
        assert_eq!(s["LinearLayout_Layout"], vec!["layout_weight"]);
    }

    #[test]
    fn finds_the_name_the_caret_is_on() {
        let text = "<LinearLayout>\n    <!-- <FrameLayout> -->\n    <Button\n        android:text=\"a\"\n        te\n        android:id = '@+id/b' />";
        let offset = text.find("te\n").unwrap() + 2;
        let site = name_site(text, offset).unwrap();
        assert_eq!((site.typed.as_str(), site.tag.as_str(), site.parent.as_deref()), ("te", "Button", Some("LinearLayout")));
        assert_eq!(site.present, vec!["android:text", "android:id"]);
        assert!(!site.has_value);
        let site = name_site("<a x=\"1\"", 4).unwrap();
        assert!(site.has_value);
        // Not a name: the tag's own name, a value, text, an end tag.
        assert_eq!(name_site("<Button|", 7), None);
        assert_eq!(name_site("<a x=\"b c\"", 8), None);
        assert_eq!(name_site("<a> b", 5), None);
        assert_eq!(name_site("</a b", 5), None);
        // A closed sibling is no parent.
        assert_eq!(name_site("<A><B></B><C/><D x", 18).unwrap().parent.as_deref(), Some("A"));
    }

    #[test]
    fn lists_a_tags_attributes_and_its_parents_layout_params() {
        // Button is a TextView is a View; in a LinearLayout.
        assert_eq!(
            names("<LinearLayout>\n<Button |"),
            vec!["android:id", "android:text", "android:background", "android:textColor", "android:layout_width", "android:layout_height", "android:layout_margin", "android:layout_weight"]
                .into_iter()
                .collect::<Vec<_>>()
                .tap_sorted()
        );
        assert_eq!(names("<LinearLayout>\n<Button android:te|"), vec!["android:text", "android:textColor"]);
        // The local name matches too.
        assert_eq!(names("<LinearLayout>\n<Button te|"), vec!["android:text", "android:textColor"]);
        // An attribute written already isn't offered again.
        assert_eq!(names("<Button android:text=\"a\" android:te|"), vec!["android:textColor"]);
        // A custom view is a View; at the root, no LinearLayout params.
        assert_eq!(names("<com.example.Chart layout_w|"), vec!["android:layout_width"]);
        assert_eq!(names("<View layout_we|"), Vec::<String>::new());
        // The snippet adds the quotes unless `=` follows.
        let items = attribute_names(&name_site("<View i", 7).unwrap(), &parse_styleables(ATTRS), 7);
        assert_eq!(items.iter().find(|(i, _)| i.text == "android:id").map(|(_, s)| s.as_str()), Some("android:id=\"$0\""));
        // A space keeps it apart from what follows, unless that ends the tag.
        let snippet = |text: &str, offset| {
            let items = attribute_names(&name_site(text, offset).unwrap(), &parse_styleables(ATTRS), offset);
            items.into_iter().find(|(i, _)| i.text == "android:id").map(|(_, s)| s)
        };
        assert_eq!(snippet("<View i\"a\"/>", 7).as_deref(), Some("android:id=\"$0\" "));
        assert_eq!(snippet("<View i/>", 7).as_deref(), Some("android:id=\"$0\""));
        assert_eq!(snippet("<View i>", 7).as_deref(), Some("android:id=\"$0\""));
        assert_eq!(snippet("<View i\n", 7).as_deref(), Some("android:id=\"$0\""));
    }

    trait TapSorted {
        fn tap_sorted(self) -> Vec<String>;
    }

    impl TapSorted for Vec<&str> {
        /// In the order `names` sorts: by score (all 0 here), then text.
        fn tap_sorted(self) -> Vec<String> {
            let mut v: Vec<String> = self.into_iter().map(str::to_owned).collect();
            v.sort();
            v
        }
    }
}

#[cfg(test)]
mod tag_tests {
    use super::*;

    fn at(text: &str) -> (String, usize) {
        let offset = text.rfind('|').unwrap();
        (text.replacen('|', "", 1), offset)
    }

    #[test]
    fn finds_a_tag_name_being_typed() {
        let (text, offset) = at("<LinearLayout>\n    <Tex|\n</LinearLayout>");
        let site = tag_site(&text, offset).unwrap();
        assert_eq!((site.typed.as_str(), site.start, site.incomplete, site.indent.as_str()), ("Tex", 20, true, "    "));
        // A tag with attributes already: no tail.
        let (text, offset) = at("<Tex| android:text=\"a\" />");
        assert!(!tag_site(&text, offset).unwrap().incomplete);
        let (text, offset) = at("<|");
        assert_eq!(tag_site(&text, offset).unwrap().typed, "");
        // Not a start tag's name.
        assert_eq!(tag_site("</Tex", 5), None);
        assert_eq!(tag_site("<a b", 4), None);
        assert_eq!(tag_site("Tex", 3), None);
    }

    #[test]
    fn lists_views_and_adds_the_required_attributes() {
        let (text, offset) = at("<LinearLayout>\n    <Tex|\n</LinearLayout>");
        let site = tag_site(&text, offset).unwrap();
        let mut items = tag_names(&site, &["com.example.TextChart".to_owned()], "    ", offset);
        items.sort_by(|a, b| b.0.score.cmp(&a.0.score).then_with(|| a.0.text.cmp(&b.0.text)));
        let names: Vec<&str> = items.iter().map(|(i, _)| i.text.as_str()).collect();
        // Shorter names first, as the prefix matcher ranks them.
        assert_eq!(names[..2], ["TextView", "TextClock"]);
        assert!(names.contains(&"com.example.TextChart"));
        assert!(!names.iter().any(|n| n.starts_with("Abs")));
        let (_, tail) = items.iter().find(|(i, _)| i.text == "TextView").unwrap();
        let tail = tail.as_ref().unwrap();
        assert_eq!(tail.text, "\n        android:layout_width=\"\"\n        android:layout_height=\"\"");
        assert_eq!(tail.values.iter().map(|r| &tail.text[..r.start]).map(|t| t.rsplit('\n').next().unwrap()).collect::<Vec<_>>(), ["        android:layout_width=\"", "        android:layout_height=\""]);
        // `include` takes a layout; `merge` nothing.
        let site = tag_site("<", 1).unwrap();
        let items = tag_names(&site, &[], "    ", 1);
        assert_eq!(items.iter().find(|(i, _)| i.text == "include").unwrap().1.as_ref().unwrap().text, "\n    layout=\"\"");
        assert_eq!(items.iter().find(|(i, _)| i.text == "merge").unwrap().1, None);
        // Nothing to add to a tag written already.
        let site = tag_site("<Te />", 3).unwrap();
        assert!(tag_names(&site, &[], "    ", 3).iter().all(|(_, t)| t.is_none()));
    }
}

#[cfg(test)]
mod app_tests {
    use super::*;

    #[test]
    fn lists_the_projects_attributes_with_its_prefix() {
        let styleables = parse_styleables(r#"<resources>
    <declare-styleable name="Chart"><attr name="barWidth" format="dimension" /></declare-styleable>
    <declare-styleable name="BaseChart"><attr name="barWidth" /><attr name="axisColor" format="color" /></declare-styleable>
    <declare-styleable name="FlowLayout_Layout"><attr name="layout_newLine" format="boolean" /></declare-styleable>
</resources>"#);
        let text = "<com.example.FlowLayout xmlns:custom=\"http://schemas.android.com/apk/res-auto\">\n<com.example.Chart custom:axisColor=\"#fff\" ";
        let site = name_site(text, text.len()).unwrap();
        let chain = ["Chart".to_owned(), "BaseChart".to_owned()];
        let names: Vec<String> = app_attribute_names(&site, &chain, &["FlowLayout".to_owned()], &styleables, "custom", text.len()).into_iter().map(|(i, _)| i.text).collect();
        assert_eq!(names, ["custom:barWidth", "custom:layout_newLine"]);
        assert_eq!(res_auto_prefix(text).as_deref(), Some("custom"));
        assert_eq!(res_auto_prefix("<a xmlns:android=\"http://schemas.android.com/apk/res/android\">"), None);
    }

    #[test]
    fn declares_the_namespace_on_the_root_tag() {
        let decl = "xmlns:app=\"http://schemas.android.com/apk/res-auto\"";
        // After xmlns:android, on its own line as that one is.
        let text = "<?xml version=\"1.0\"?>\n<!-- <x> -->\n<LinearLayout xmlns:android=\"http://schemas.android.com/apk/res/android\"\n    android:orientation=\"vertical\">";
        let (at, insert) = xmlns_insertion(text, "app").unwrap();
        assert_eq!(&text[..at], "<?xml version=\"1.0\"?>\n<!-- <x> -->\n<LinearLayout xmlns:android=\"http://schemas.android.com/apk/res/android\"");
        assert_eq!(insert, format!("\n    {decl}"));
        let text = "<LinearLayout\n    xmlns:android=\"a\"\n    android:orientation=\"vertical\">";
        let (at, insert) = xmlns_insertion(text, "app").unwrap();
        assert_eq!(&text[..at], "<LinearLayout\n    xmlns:android=\"a\"");
        assert_eq!(insert, format!("\n    {decl}"));
        // No namespace yet: after the name.
        let (at, insert) = xmlns_insertion("<FrameLayout>", "app").unwrap();
        assert_eq!((at, insert), (12, format!(" {decl}")));
    }
}
