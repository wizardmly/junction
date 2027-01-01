//! Quick Documentation for an Android resource, laid out as Android Studio's
//! `AndroidJavaDocRenderer` does: the value alone for one declaration, else
//! a table by source set and configuration; colours as swatches, drawables
//! as pictures, references as `@color/a => #FF0000`. The output is the
//! popup's markdown.

use crate::domain::android_resources::{field_name, folder_order, unescape};
use crate::domain::drawable::base64;

/// One declaration's row.
pub struct Row {
    /// The source set and module (`main (app)`); None for the framework's.
    pub source: Option<String>,
    /// The build uses this source set: AS shows its name bold.
    pub selected: bool,
    /// The folder as the table names it: `Default`, `night`, `drawable-hdpi`.
    pub configuration: String,
    /// Markdown, line by line.
    pub value: Vec<String>,
}

/// One declaration gives its value; several a table.
pub fn layout(rows: &[Row]) -> String {
    if let [row] = rows {
        // Paragraphs: a line break after a picture would be the picture's.
        return row.value.join("\n\n");
    }
    let sources = rows.iter().any(|r| r.source.is_some());
    let mut out = String::from(if sources { "| Flavor/Library | Configuration | Value |\n|---|---|---|\n" } else { "| Configuration | Value |\n|---|---|\n" });
    let mut previous: Option<&str> = None;
    let mut seen: Vec<&str> = Vec::new();
    for row in rows {
        out.push('|');
        if sources {
            let source = row.source.as_deref().unwrap_or("");
            let shown = match () {
                _ if previous == Some(source) || source.is_empty() => String::new(),
                _ if row.selected => format!("**{}**", escape(source)),
                _ => escape(source),
            };
            previous = Some(source);
            out.push_str(&format!(" {shown} |"));
        }
        // An earlier row of the same folder hides this one.
        let hidden = seen.contains(&row.configuration.as_str());
        seen.push(&row.configuration);
        let value = row.value.join("<br>");
        let value = if hidden && !value.is_empty() { format!("~~{value}~~") } else { value };
        out.push_str(&format!(" {} | {value} |\n", escape(&row.configuration)));
    }
    out
}

/// `values` is `Default`, `values-night` is `night`; others keep their name.
pub fn configuration_name(folder: &str) -> String {
    match folder.strip_prefix("values") {
        Some("") => "Default".into(),
        Some(rest) if rest.starts_with('-') => rest[1..].into(),
        _ => folder.into(),
    }
}

/// The order of one source set's rows: lower densities first, then the
/// unqualified folder before the rest.
pub fn row_order(folder: &str) -> (usize, (bool, &str)) {
    let density = ["ldpi", "mdpi", "tvdpi", "hdpi", "xhdpi", "xxhdpi", "xxxhdpi"].iter().position(|d| folder.split('-').any(|p| p == *d)).map_or(0, |i| i + 1);
    (density, folder_order(folder))
}

/// A declaration's module and source set, from its path:
/// `feature/home/src/debug/res/…` is `("feature/home", "debug")`.
pub fn source_set(path: &str) -> Option<(&str, &str)> {
    let (before, _) = path.rsplit_once("/res/")?;
    let (module, set) = match before.rsplit_once("/src/") {
        Some((module, set)) => (module, set),
        None => ("", before.strip_prefix("src/")?),
    };
    (!set.is_empty() && !set.contains('/')).then_some((module, set))
}

/// Text as it reads, whatever markdown it looks like.
pub fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if c.is_ascii_punctuation() {
            out.push('\\');
        }
        out.push(if c == '\n' || c == '\r' || c == '\t' { ' ' } else { c });
    }
    out
}

/// A reference's resolution: `@color/a => @color/b => #FF0000`, files by
/// their name.
pub fn chain(reference: &str, values: &[String]) -> String {
    let mut out = escape(reference);
    for value in values {
        let shown = if value.starts_with('@') || value.starts_with('?') { value.as_str() } else { value.rsplit('/').next().unwrap_or(value) };
        out.push_str(" \\=\\> ");
        out.push_str(&escape(shown));
    }
    out
}

/// `#RRGGBB`, with the alpha first when not opaque.
pub fn color_hex(rgba: u32) -> String {
    match rgba & 0xFF {
        0xFF => format!("#{:06X}", rgba >> 8),
        a => format!("#{a:02X}{:06X}", rgba >> 8),
    }
}

/// An `<img>` with its size: a markdown image beside other text would be
/// shrunk to the line's height.
fn image(alt: &str, width: f32, height: f32, svg: &str) -> String {
    let alt: String = alt.chars().filter(|c| !"\"<>&|".contains(*c)).collect();
    format!("<img src=\"data:image/svg+xml;base64,{}\" alt=\"{alt}\" width=\"{}\" height=\"{}\">", base64(svg.as_bytes()), width.round(), height.round())
}

/// The colour's block with its value written on it; `small` inside a list.
pub fn swatch(rgba: u32, small: bool) -> String {
    let (width, height) = if small { (66, 33) } else { (200, 100) };
    let (r, g, b, a) = (rgba >> 24, (rgba >> 16) & 0xFF, (rgba >> 8) & 0xFF, rgba & 0xFF);
    // Over the popup, a transparent colour is mostly the popup's.
    let dark = a > 127 && (299 * r + 587 * g + 114 * b) / 1000 < 128;
    let text = if dark { "#FFFFFF" } else if a > 127 { "#000000" } else { "#808080" };
    let hex = color_hex(rgba);
    let svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{width}\" height=\"{height}\"><rect width=\"{width}\" height=\"{height}\" fill=\"#{:06X}\" fill-opacity=\"{}\"/><text x=\"{}\" y=\"{}\" text-anchor=\"middle\" font-family=\"sans-serif\" font-size=\"{}\" fill=\"{text}\">{hex}</text></svg>",
        rgba >> 8,
        a as f32 / 255.,
        width / 2,
        height / 2 + 4,
        if small { 10 } else { 13 },
    );
    image(&hex, width as f32, height as f32, &svg)
}

/// A picture on the grey panel AS draws drawables on. `inner` is an SVG
/// element `width` by `height`.
pub fn picture(alt: &str, width: f32, height: f32, inner: &str) -> String {
    let (outer_width, outer_height) = (width + 20., height + 20.);
    let svg = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{outer_width}\" height=\"{outer_height}\"><rect width=\"{outer_width}\" height=\"{outer_height}\" fill=\"#808080\"/><g transform=\"translate(10 10)\">{inner}</g></svg>");
    image(alt, outer_width, outer_height, &svg)
}

/// `48×48 px (16×16 dp @ xxhdpi)`; a folder without a density is mdpi.
pub fn size_line(width: u32, height: u32, folder: &str) -> String {
    let (name, dpi) = [("ldpi", 120), ("mdpi", 160), ("tvdpi", 213), ("hdpi", 240), ("xhdpi", 320), ("xxhdpi", 480), ("xxxhdpi", 640)]
        .into_iter()
        .find(|(d, _)| folder.split('-').any(|p| p == *d))
        .unwrap_or(("mdpi", 160));
    format!("{width}×{height} px ({}×{} dp @ {name})", width * 160 / dpi, height * 160 / dpi)
}

/// What a `values` file declares for one name.
#[derive(Debug, PartialEq)]
pub enum Value {
    Text(String),
    Array(Vec<String>),
    Style { name: String, parent: Option<String>, items: Vec<(String, String)> },
}

fn text_of(node: roxmltree::Node) -> String {
    let text: String = node.descendants().filter(|n| n.is_text()).filter_map(|n| n.text()).collect();
    unescape(text.trim())
}

/// The declaration of `kind` named `name` (as `R` spells it) in a `values`
/// file.
pub fn value_in(xml: &str, kind: &str, name: &str) -> Option<Value> {
    let doc = roxmltree::Document::parse(xml).ok()?;
    let node = doc.root_element().children().filter(|n| n.is_element()).find(|n| {
        let tag = n.tag_name().name();
        let of_kind = match tag {
            "item" => n.attribute("type") == Some(kind),
            "string-array" | "integer-array" | "array" => kind == "array",
            _ => tag == kind,
        };
        of_kind && n.attribute("name").is_some_and(|n| field_name(n) == name)
    })?;
    Some(match kind {
        "array" => Value::Array(node.children().filter(|n| n.has_tag_name("item")).map(text_of).collect()),
        "style" => {
            let declared = node.attribute("name")?.to_owned();
            // `Theme.App.Dark` without a `parent` takes `Theme.App`.
            let parent = match node.attribute("parent") {
                Some(p) => (!p.is_empty()).then(|| p.to_owned()),
                None => declared.rsplit_once('.').map(|(p, _)| p.to_owned()),
            };
            let items = node.children().filter(|n| n.has_tag_name("item")).filter_map(|n| Some((n.attribute("name")?.to_owned(), text_of(n)))).collect();
            Value::Style { name: declared, parent, items }
        }
        _ => Value::Text(text_of(node)),
    })
}

/// A colour state list's items: the states, the colour and its alpha.
pub fn color_states(xml: &str) -> Vec<(String, String, f32)> {
    const ANDROID: &str = "http://schemas.android.com/apk/res/android";
    let Ok(doc) = roxmltree::Document::parse(xml) else { return Vec::new() };
    if !doc.root_element().has_tag_name("selector") {
        return Vec::new();
    }
    doc.root_element()
        .children()
        .filter(|n| n.has_tag_name("item"))
        .filter_map(|item| {
            let color = item.attribute((ANDROID, "color"))?.to_owned();
            let alpha = item.attribute((ANDROID, "alpha")).and_then(|a| a.parse().ok()).unwrap_or(1.);
            let states: Vec<String> = item
                .attributes()
                .filter_map(|a| {
                    let state = a.name().strip_prefix("state_")?.replace('_', " ");
                    Some(if a.value() == "true" { state } else { format!("not {state}") })
                })
                .collect();
            Some((if states.is_empty() { "default".into() } else { states.join(", ") }, color, alpha))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(source: Option<&str>, configuration: &str, value: &str) -> Row {
        Row { source: source.map(str::to_owned), selected: true, configuration: configuration.into(), value: vec![value.into()] }
    }

    #[test]
    fn one_declaration_is_its_value() {
        assert_eq!(layout(&[row(Some("main (app)"), "Default", "Hello")]), "Hello");
    }

    #[test]
    fn several_are_a_table_striking_the_hidden() {
        let shown = layout(&[row(Some("debug (app)"), "Default", "a"), row(Some("main (app)"), "Default", "b"), row(Some("main (app)"), "night", "c")]);
        assert_eq!(shown, "| Flavor/Library | Configuration | Value |\n|---|---|---|\n| **debug \\(app\\)** | Default | a |\n| **main \\(app\\)** | Default | ~~b~~ |\n|  | night | c |\n");
        assert!(layout(&[row(None, "Default", "a"), row(None, "night", "b")]).starts_with("| Configuration | Value |"));
    }

    #[test]
    fn names_and_orders_the_folders() {
        assert_eq!(configuration_name("values"), "Default");
        assert_eq!(configuration_name("values-zh-rCN"), "zh-rCN");
        assert_eq!(configuration_name("drawable-night"), "drawable-night");
        let mut folders = ["drawable-xxhdpi", "drawable-night", "drawable-mdpi", "drawable"];
        folders.sort_by_key(|f| row_order(f));
        assert_eq!(folders, ["drawable", "drawable-night", "drawable-mdpi", "drawable-xxhdpi"]);
        assert_eq!(source_set("app/src/main/res/values/s.xml"), Some(("app", "main")));
        assert_eq!(source_set("src/debug/res/values/s.xml"), Some(("", "debug")));
        assert_eq!(source_set("/sdk/platforms/android-35/data/res/values/s.xml"), None);
    }

    #[test]
    fn colors_and_sizes() {
        assert_eq!(color_hex(0x6200EEFF), "#6200EE");
        assert_eq!(color_hex(0x6200EE80), "#806200EE");
        assert!(swatch(0x000000FF, false).starts_with("<img src=\"data:image/svg+xml;base64,"));
        assert!(swatch(0x000000FF, false).ends_with("alt=\"#000000\" width=\"200\" height=\"100\">"));
        assert_eq!(size_line(48, 96, "drawable-xxhdpi-v4"), "48×96 px (16×32 dp @ xxhdpi)");
        assert_eq!(size_line(10, 10, "drawable"), "10×10 px (10×10 dp @ mdpi)");
    }

    #[test]
    fn reads_values() {
        let xml = r#"<resources><string name="a.b">"Say \"hi\" &amp; <b>bye</b>"</string><string-array name="l"><item>x</item><item>@string/a.b</item></string-array>
            <style name="Theme.App.Dark"><item name="android:windowBackground">@color/bg</item></style></resources>"#;
        assert_eq!(value_in(xml, "string", "a_b"), Some(Value::Text("Say \"hi\" & bye".into())));
        assert_eq!(value_in(xml, "array", "l"), Some(Value::Array(vec!["x".into(), "@string/a.b".into()])));
        assert_eq!(value_in(xml, "style", "Theme_App_Dark"), Some(Value::Style { name: "Theme.App.Dark".into(), parent: Some("Theme.App".into()), items: vec![("android:windowBackground".into(), "@color/bg".into())] }));
        assert_eq!(value_in(xml, "color", "a_b"), None);
    }

    #[test]
    fn reads_color_state_lists() {
        let xml = r##"<selector xmlns:android="http://schemas.android.com/apk/res/android"><item android:state_enabled="false" android:color="@color/a" android:alpha="0.5"/><item android:color="#fff"/></selector>"##;
        assert_eq!(color_states(xml), [("not enabled".into(), "@color/a".into(), 0.5), ("default".into(), "#fff".into(), 1.)]);
    }

    #[test]
    fn escapes_markdown() {
        assert_eq!(escape("a|b *c*\n<d>"), "a\\|b \\*c\\* \\<d\\>");
        assert_eq!(chain("@drawable/a", &["@drawable/b".into(), "app/src/main/res/drawable/b.png".into()]), "\\@drawable\\/a \\=\\> \\@drawable\\/b \\=\\> b\\.png");
    }
}
