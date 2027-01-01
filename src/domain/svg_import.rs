//! Vector Asset's SVG import: an SVG file turned into an Android
//! VectorDrawable as Android Studio writes one. Shapes become paths,
//! `transform`s and the viewBox's offset are worked into the path data,
//! styles (attributes, `style`, simple `<style>` selectors) are inherited;
//! what a vector can't hold is listed in `warnings`.

use std::collections::HashMap;
use std::fmt::Write as _;

use roxmltree::{Document, Node};

mod path;

use path::{Matrix, Segment};

/// A path of the vector, colors as `0xAARRGGBB`.
#[derive(Clone, Debug, PartialEq)]
pub struct VectorPath {
    pub data: String,
    pub fill: Option<u32>,
    pub fill_alpha: f32,
    pub stroke: Option<u32>,
    pub stroke_alpha: f32,
    pub stroke_width: f32,
    pub line_cap: &'static str,
    pub line_join: &'static str,
    pub miter: f32,
    pub even_odd: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SvgImport {
    /// The drawing's own size, which the vector's dp size starts from.
    pub width: f32,
    pub height: f32,
    pub viewport: (f32, f32),
    pub paths: Vec<VectorPath>,
    /// What was left out or approximated.
    pub warnings: Vec<String>,
}

/// What the wizard sets on the vector.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VectorOptions {
    /// In dp.
    pub width: f32,
    pub height: f32,
    /// 0 to 1.
    pub alpha: f32,
    pub auto_mirrored: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Paint {
    None,
    Color(u32),
}

/// A property's computed values, inherited down the tree.
#[derive(Clone)]
struct Style {
    fill: Paint,
    stroke: Paint,
    stroke_width: f32,
    fill_opacity: f32,
    stroke_opacity: f32,
    /// `opacity`, multiplied down the groups.
    opacity: f32,
    even_odd: bool,
    line_cap: &'static str,
    line_join: &'static str,
    miter: f32,
    color: u32,
    visible: bool,
}

impl Default for Style {
    fn default() -> Self {
        Self {
            fill: Paint::Color(0xff00_0000),
            stroke: Paint::None,
            stroke_width: 1.,
            fill_opacity: 1.,
            stroke_opacity: 1.,
            opacity: 1.,
            even_odd: false,
            line_cap: "butt",
            line_join: "miter",
            miter: 4.,
            color: 0xff00_0000,
            visible: true,
        }
    }
}

/// `<style>` rules: a selector (`.a`, `#b`, `path`, `*`) and its declarations.
type Css = Vec<(String, Vec<(String, String)>)>;

fn declarations(text: &str) -> Vec<(String, String)> {
    text.split(';').filter_map(|d| d.split_once(':')).map(|(k, v)| (k.trim().to_ascii_lowercase(), v.trim().trim_end_matches("!important").trim().to_owned())).collect()
}

fn css_rules(doc: &Document) -> Css {
    let mut rules = Vec::new();
    for style in doc.descendants().filter(|n| n.tag_name().name() == "style") {
        let mut text: String = style.descendants().filter_map(|n| n.text()).collect();
        while let Some(start) = text.find("/*") {
            let end = text[start..].find("*/").map_or(text.len(), |e| start + e + 2);
            text.replace_range(start..end, "");
        }
        for block in text.split('}') {
            let Some((selectors, body)) = block.split_once('{') else { continue };
            let body = declarations(body);
            rules.extend(selectors.split(',').map(|s| (s.trim().to_owned(), body.clone())));
        }
    }
    rules
}

/// The number a value starts with (`24px`, `.5`).
fn number(text: &str) -> Option<f32> {
    let text = text.trim();
    let end = text
        .char_indices()
        .find(|&(i, c)| !(c.is_ascii_digit() || c == '.' || ((c == '-' || c == '+') && (i == 0 || text[..i].ends_with(['e', 'E']))) || ((c == 'e' || c == 'E') && text[i + 1..].starts_with(|n: char| n.is_ascii_digit() || n == '-' || n == '+'))))
        .map_or(text.len(), |(i, _)| i);
    text[..end].parse().ok().filter(|v: &f32| v.is_finite())
}

/// A length, percentages of `whole`.
fn length(text: &str, whole: f32) -> Option<f32> {
    let value = number(text)?;
    Some(if text.trim().ends_with('%') { value * whole / 100. } else { value })
}

fn opacity(text: &str) -> Option<f32> {
    length(text, 1.).map(|v| v.clamp(0., 1.))
}

const NAMED_COLORS: &[(&str, u32)] = &[
    ("black", 0x000000), ("white", 0xffffff), ("red", 0xff0000), ("lime", 0x00ff00), ("green", 0x008000), ("blue", 0x0000ff), ("yellow", 0xffff00),
    ("cyan", 0x00ffff), ("aqua", 0x00ffff), ("magenta", 0xff00ff), ("fuchsia", 0xff00ff), ("gray", 0x808080), ("grey", 0x808080), ("silver", 0xc0c0c0),
    ("maroon", 0x800000), ("olive", 0x808000), ("navy", 0x000080), ("purple", 0x800080), ("teal", 0x008080), ("orange", 0xffa500), ("pink", 0xffc0cb),
    ("brown", 0xa52a2a), ("gold", 0xffd700), ("indigo", 0x4b0082), ("violet", 0xee82ee), ("darkgray", 0xa9a9a9), ("darkgrey", 0xa9a9a9),
    ("lightgray", 0xd3d3d3), ("lightgrey", 0xd3d3d3), ("dimgray", 0x696969), ("darkblue", 0x00008b), ("lightblue", 0xadd8e6), ("darkgreen", 0x006400),
    ("lightgreen", 0x90ee90), ("darkred", 0x8b0000), ("coral", 0xff7f50), ("crimson", 0xdc143c), ("salmon", 0xfa8072), ("tomato", 0xff6347),
    ("turquoise", 0x40e0d0), ("khaki", 0xf0e68c), ("beige", 0xf5f5dc), ("ivory", 0xfffff0),
];

/// A CSS color as `0xAARRGGBB`.
fn color(text: &str) -> Option<u32> {
    let text = text.trim().to_ascii_lowercase();
    if let Some(hex) = text.strip_prefix('#') {
        if !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let digit = |i: usize| u32::from_str_radix(&hex[i..=i], 16).unwrap_or(0) * 17;
        let byte = |i: usize| u32::from_str_radix(&hex[i..i + 2], 16).unwrap_or(0);
        let (r, g, b, a) = match hex.len() {
            3 => (digit(0), digit(1), digit(2), 255),
            4 => (digit(0), digit(1), digit(2), digit(3)),
            6 => (byte(0), byte(2), byte(4), 255),
            8 => (byte(0), byte(2), byte(4), byte(6)),
            _ => return None,
        };
        return Some(a << 24 | r << 16 | g << 8 | b);
    }
    if let Some(body) = text.strip_prefix("rgb") {
        let body = body.trim_start_matches('a').trim().trim_start_matches('(').trim_end_matches(')');
        let parts: Vec<&str> = body.split([',', ' ', '/']).filter(|p| !p.is_empty()).collect();
        let channel = |i: usize| parts.get(i).and_then(|p| length(p, 255.)).map(|v| v.round().clamp(0., 255.) as u32);
        let alpha = parts.get(3).and_then(|p| opacity(p)).map_or(255, |a| (a * 255.).round() as u32);
        return Some(alpha << 24 | channel(0)? << 16 | channel(1)? << 8 | channel(2)?);
    }
    NAMED_COLORS.iter().find(|(name, _)| *name == text).map(|(_, rgb)| 0xff00_0000 | rgb)
}

struct Importer<'a, 'input> {
    ids: HashMap<&'a str, Node<'a, 'input>>,
    css: Css,
    /// The viewBox, for percentages.
    view: (f32, f32),
    paths: Vec<VectorPath>,
    warnings: Vec<String>,
}

impl<'a, 'input> Importer<'a, 'input> {
    fn warn(&mut self, message: impl Into<String>) {
        let message = message.into();
        if !self.warnings.contains(&message) {
            self.warnings.push(message);
        }
    }

    /// The declarations that apply to an element, the winning ones last:
    /// presentation attributes, `<style>` rules by specificity, `style`.
    fn declared(&self, node: Node) -> Vec<(String, String)> {
        let mut out: Vec<(String, String)> = node.attributes().filter(|a| a.namespace().is_none() && a.name() != "style").map(|a| (a.name().to_owned(), a.value().to_owned())).collect();
        let classes: Vec<&str> = node.attribute("class").map(|c| c.split_whitespace().collect()).unwrap_or_default();
        let id = node.attribute("id");
        let name = node.tag_name().name();
        let matches: [&dyn Fn(&str) -> bool; 3] = [
            &|s| s == "*" || s == name,
            &|s| s.strip_prefix('.').is_some_and(|c| classes.contains(&c)),
            &|s| s.strip_prefix('#').is_some_and(|i| id == Some(i)),
        ];
        for matching in matches {
            for (selector, body) in &self.css {
                if matching(selector) {
                    out.extend(body.iter().cloned());
                }
            }
        }
        out.extend(declarations(node.attribute("style").unwrap_or_default()));
        out
    }

    /// A gradient's first color, following `href`.
    fn gradient_color(&self, id: &str) -> Option<u32> {
        let mut node = *self.ids.get(id)?;
        for _ in 0..8 {
            if let Some(stop) = node.children().find(|c| c.tag_name().name() == "stop") {
                return self.declared(stop).iter().rev().find(|(k, _)| k == "stop-color").and_then(|(_, v)| color(v));
            }
            node = *self.ids.get(href(node)?.strip_prefix('#')?)?;
        }
        None
    }

    fn paint(&mut self, value: &str, current: u32) -> Option<Paint> {
        let value = value.trim();
        if value.eq_ignore_ascii_case("none") || value.eq_ignore_ascii_case("transparent") {
            return Some(Paint::None);
        }
        if value.eq_ignore_ascii_case("currentColor") {
            return Some(Paint::Color(current));
        }
        if value.eq_ignore_ascii_case("inherit") {
            return None;
        }
        if let Some(reference) = value.strip_prefix("url(") {
            let id = reference.split(')').next().unwrap_or_default().trim_matches(['"', '\'', ' ']).trim_start_matches('#');
            let first = self.gradient_color(id);
            self.warn("Gradients and patterns aren't converted: the first color is used");
            return Some(first.map_or(Paint::Color(0xff00_0000), Paint::Color));
        }
        match color(value) {
            Some(color) => Some(Paint::Color(color)),
            None => {
                self.warn(format!("Unknown color '{value}'"));
                None
            }
        }
    }

    fn style(&mut self, node: Node, parent: &Style) -> Style {
        let mut style = parent.clone();
        let declared = self.declared(node);
        // `currentColor` reads `color` wherever it is written.
        if let Some(c) = declared.iter().rev().find(|(k, _)| k == "color").and_then(|(_, v)| color(v)) {
            style.color = c;
        }
        let mut own_opacity = 1.;
        let mut visible = true;
        for (property, value) in &declared {
            match property.as_str() {
                "fill" => style.fill = self.paint(value, style.color).unwrap_or(style.fill),
                "stroke" => style.stroke = self.paint(value, style.color).unwrap_or(style.stroke),
                "stroke-width" => style.stroke_width = length(value, self.view.0).unwrap_or(style.stroke_width),
                "fill-opacity" => style.fill_opacity = opacity(value).unwrap_or(style.fill_opacity),
                "stroke-opacity" => style.stroke_opacity = opacity(value).unwrap_or(style.stroke_opacity),
                "opacity" => own_opacity = opacity(value).unwrap_or(own_opacity),
                "fill-rule" => style.even_odd = value == "evenodd",
                "stroke-linecap" => style.line_cap = ["butt", "round", "square"].into_iter().find(|v| v == value).unwrap_or(style.line_cap),
                "stroke-linejoin" => style.line_join = ["miter", "round", "bevel"].into_iter().find(|v| v == value).unwrap_or(style.line_join),
                "stroke-miterlimit" => style.miter = number(value).unwrap_or(style.miter),
                "display" => visible = value != "none",
                "visibility" => style.visible = value != "hidden" && value != "collapse",
                "clip-path" if value != "none" => self.warn("clip-path isn't converted"),
                "mask" if value != "none" => self.warn("mask isn't converted"),
                "filter" if value != "none" => self.warn("filter isn't converted"),
                "stroke-dasharray" if value != "none" => self.warn("Dashed strokes are drawn solid"),
                _ => {}
            }
        }
        style.opacity *= own_opacity;
        if !visible {
            style.opacity = -1.;
        }
        style
    }

    fn element(&mut self, node: Node<'a, 'input>, matrix: Matrix, parent: &Style, depth: u32) {
        let name = node.tag_name().name();
        match name {
            "defs" | "style" | "title" | "desc" | "metadata" | "linearGradient" | "radialGradient" | "pattern" | "clipPath" | "mask" | "filter" | "marker" | "namedview" => return,
            _ => {}
        }
        let style = self.style(node, parent);
        // `display: none` takes the whole subtree.
        if style.opacity < 0. || depth > 16 {
            return;
        }
        let matrix = node.attribute("transform").map_or(matrix, |t| matrix.then(Matrix::parse(t)));
        let attr = |name: &str, whole: f32| node.attribute(name).and_then(|v| length(v, whole));
        let (w, h) = self.view;
        let segments = match name {
            "svg" | "g" | "a" | "switch" | "symbol" => {
                for child in node.children().filter(|c| c.is_element()) {
                    self.element(child, matrix, &style, depth + 1);
                }
                return;
            }
            "use" => {
                let target = href(node).and_then(|r| r.strip_prefix('#')).and_then(|id| self.ids.get(id)).copied();
                let Some(target) = target else { return self.warn("<use> of a missing element") };
                let at = matrix.then(Matrix::translate(attr("x", w).unwrap_or(0.), attr("y", h).unwrap_or(0.)));
                return self.element(target, at, &style, depth + 1);
            }
            "path" => path::parse(node.attribute("d").unwrap_or_default()),
            "rect" => {
                let (x, y) = (attr("x", w).unwrap_or(0.), attr("y", h).unwrap_or(0.));
                let (rw, rh) = (attr("width", w).unwrap_or(0.), attr("height", h).unwrap_or(0.));
                let (rx, ry) = (attr("rx", w), attr("ry", h));
                let (rx, ry) = (rx.or(ry).unwrap_or(0.), ry.or(rx).unwrap_or(0.));
                if rw <= 0. || rh <= 0. {
                    return;
                }
                path::rect(x, y, rw, rh, rx.clamp(0., rw / 2.), ry.clamp(0., rh / 2.))
            }
            "circle" | "ellipse" => {
                let (cx, cy) = (attr("cx", w).unwrap_or(0.), attr("cy", h).unwrap_or(0.));
                let radius = attr("r", (w + h) / 2.);
                let (rx, ry) = (radius.or_else(|| attr("rx", w)).unwrap_or(0.), radius.or_else(|| attr("ry", h)).unwrap_or(0.));
                if rx <= 0. || ry <= 0. {
                    return;
                }
                path::ellipse(cx, cy, rx, ry)
            }
            "line" => vec![
                Segment::Move(attr("x1", w).unwrap_or(0.), attr("y1", h).unwrap_or(0.)),
                Segment::Line(attr("x2", w).unwrap_or(0.), attr("y2", h).unwrap_or(0.)),
            ],
            "polyline" | "polygon" => path::polyline(node.attribute("points").unwrap_or_default(), name == "polygon"),
            other => return self.warn(format!("<{other}> isn't supported")),
        };
        self.shape(name, segments, matrix, &style);
    }

    fn shape(&mut self, name: &str, segments: Vec<Segment>, matrix: Matrix, style: &Style) {
        if !style.visible || segments.len() < 2 {
            return;
        }
        let argb = |paint: Paint| match paint {
            Paint::None => None,
            Paint::Color(c) => Some(c),
        };
        // A line has no inside.
        let fill = argb(style.fill).filter(|_| name != "line");
        let stroke = argb(style.stroke).filter(|_| style.stroke_width > 0.);
        if fill.is_none() && stroke.is_none() {
            return;
        }
        self.paths.push(VectorPath {
            data: path::write(&path::transform(segments, matrix)),
            fill,
            fill_alpha: style.fill_opacity * style.opacity,
            stroke,
            stroke_alpha: style.stroke_opacity * style.opacity,
            stroke_width: style.stroke_width * matrix.scale(),
            line_cap: style.line_cap,
            line_join: style.line_join,
            miter: style.miter,
            even_odd: style.even_odd,
        });
    }
}

/// `href` or `xlink:href`.
fn href<'a>(node: Node<'a, '_>) -> Option<&'a str> {
    node.attributes().find(|a| a.name() == "href").map(|a| a.value())
}

pub fn parse(svg: &str) -> Result<SvgImport, String> {
    let options = roxmltree::ParsingOptions { allow_dtd: true, ..Default::default() };
    let doc = Document::parse_with_options(svg, options).map_err(|e| format!("Not a readable SVG file: {e}"))?;
    let root = doc.root_element();
    if root.tag_name().name() != "svg" {
        return Err("Not an SVG file".to_owned());
    }
    let view: Option<Vec<f32>> = root.attribute("viewBox").map(|v| v.split([' ', ',']).filter(|p| !p.is_empty()).filter_map(|p| p.parse().ok()).collect());
    let view = view.filter(|v| v.len() == 4 && v[2] > 0. && v[3] > 0.);
    let size = |name: &str| root.attribute(name).filter(|v| !v.trim().ends_with('%')).and_then(number).filter(|v| *v > 0.);
    let (min, viewport) = match &view {
        Some(v) => ((v[0], v[1]), (v[2], v[3])),
        None => {
            let (Some(w), Some(h)) = (size("width"), size("height")) else { return Err("The SVG has neither a viewBox nor a size".to_owned()) };
            ((0., 0.), (w, h))
        }
    };
    let (width, height) = (size("width").unwrap_or(viewport.0), size("height").unwrap_or(viewport.1));
    let mut importer = Importer {
        ids: doc.descendants().filter_map(|n| Some((n.attribute("id")?, n))).collect(),
        css: css_rules(&doc),
        view: viewport,
        paths: Vec::new(),
        warnings: Vec::new(),
    };
    importer.element(root, Matrix::translate(-min.0, -min.1), &Style::default(), 0);
    if importer.paths.is_empty() {
        return Err(match importer.warnings.first() {
            Some(warning) => format!("Nothing to draw: {warning}"),
            None => "The SVG has no shapes to draw".to_owned(),
        });
    }
    Ok(SvgImport { width, height, viewport, paths: importer.paths, warnings: importer.warnings })
}

/// The `res/drawable` file's XML.
pub fn vector_xml(import: &SvgImport, options: &VectorOptions) -> String {
    let n = path::format;
    let mut out = format!(
        "<vector xmlns:android=\"http://schemas.android.com/apk/res/android\"\n    android:width=\"{}dp\"\n    android:height=\"{}dp\"\n    android:viewportWidth=\"{}\"\n    android:viewportHeight=\"{}\"",
        n(options.width),
        n(options.height),
        n(import.viewport.0),
        n(import.viewport.1)
    );
    if options.alpha < 1. {
        let _ = write!(out, "\n    android:alpha=\"{}\"", n(options.alpha));
    }
    if options.auto_mirrored {
        out.push_str("\n    android:autoMirrored=\"true\"");
    }
    out.push_str(">\n");
    for path in &import.paths {
        let mut attrs: Vec<(&str, String)> = Vec::new();
        // A color's own alpha and its opacity make one.
        let split = |argb: u32, alpha: f32| (format!("#FF{:06X}", argb & 0x00ff_ffff), alpha * (argb >> 24) as f32 / 255.);
        match path.fill {
            Some(argb) => {
                let (color, alpha) = split(argb, path.fill_alpha);
                attrs.push(("fillColor", color));
                if alpha < 1. {
                    attrs.push(("fillAlpha", n(alpha)));
                }
            }
            None => attrs.push(("fillColor", "#00000000".to_owned())),
        }
        if path.even_odd && path.fill.is_some() {
            attrs.push(("fillType", "evenOdd".to_owned()));
        }
        attrs.push(("pathData", path.data.clone()));
        if let Some(argb) = path.stroke {
            let (color, alpha) = split(argb, path.stroke_alpha);
            attrs.push(("strokeColor", color));
            if alpha < 1. {
                attrs.push(("strokeAlpha", n(alpha)));
            }
            attrs.push(("strokeWidth", n(path.stroke_width)));
            if path.line_cap != "butt" {
                attrs.push(("strokeLineCap", path.line_cap.to_owned()));
            }
            if path.line_join != "miter" {
                attrs.push(("strokeLineJoin", path.line_join.to_owned()));
            } else if path.miter != 4. {
                attrs.push(("strokeMiterLimit", n(path.miter)));
            }
        }
        out.push_str("    <path");
        for (name, value) in attrs {
            let _ = write!(out, "\n        android:{name}=\"{value}\"");
        }
        out.push_str("/>\n");
    }
    out.push_str("</vector>\n");
    out
}

/// `ic_arrow_back` for `Arrow back.svg`.
pub fn default_name(file_name: &str) -> String {
    let stem = file_name.rsplit_once('.').map_or(file_name, |(s, _)| s);
    let words: Vec<String> = stem.split(|c: char| !c.is_ascii_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_ascii_lowercase).collect();
    match words.first().map(String::as_str) {
        None => "ic_vector".to_owned(),
        Some("ic") => words.join("_"),
        Some(_) => format!("ic_{}", words.join("_")),
    }
}

pub fn name_error(name: &str) -> Option<String> {
    let Some(first) = name.chars().next() else { return Some("Please enter a name".to_owned()) };
    if !first.is_ascii_lowercase() {
        return Some("A resource name must start with a lowercase letter".to_owned());
    }
    name.chars().find(|c| !(c.is_ascii_lowercase() || c.is_ascii_digit() || *c == '_')).map(|c| format!("'{c}' is not a valid resource name character"))
}

/// The `res` folder a vector goes to when New is asked from `folder`
/// (relative, `""` for none): the one it is in, else the `main` source
/// set's of the folder's module, else the app's or the first module's.
pub fn res_dir(folder: &str, files: &[String]) -> Option<String> {
    let parts: Vec<&str> = folder.split('/').collect();
    if let Some(at) = parts.iter().position(|p| *p == "res") {
        return Some(parts[..=at].join("/"));
    }
    let res = |module: &str| format!("{}src/main/res", if module.is_empty() { String::new() } else { format!("{module}/") });
    let has = |dir: &str| files.iter().any(|f| f.starts_with(dir) && f[dir.len()..].starts_with('/'));
    let module = folder.split("/src/").next().unwrap_or_default();
    if !module.is_empty() {
        return Some(res(module));
    }
    let first = || files.iter().find_map(|f| f.find("src/main/res/").map(|at| f[..at + "src/main/res".len()].to_owned()));
    Some(res("app")).filter(|_| has("app/src/main")).or_else(first)
}

#[cfg(test)]
mod tests;
