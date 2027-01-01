//! The Quick Documentation of an Android resource reference: every
//! declaration of it, each configuration's value resolved as far as the
//! project's (and the SDK's) resources go.

use std::path::Path;

use crate::domain::android_resources::{self as res, Declaration, ResourceRef};
use crate::domain::drawable;
use crate::domain::resource_doc::{self as doc, Row, Value};
use crate::usecase::android_resources::{with_lookup, ResourceTable};

/// How many references are followed, and how many parents of a style.
const DEPTH: usize = 8;
/// A drawable XML is drawn this many pixels on its longer side.
const DRAWN: f32 = 100.;
/// A bitmap is shown no wider than the popup holds.
const WIDEST: f32 = 400.;

pub struct ResourceDoc<'a> {
    pub table: &'a ResourceTable,
    /// The SDK's `android.` resources.
    pub framework: Option<&'a ResourceTable>,
    pub root: &'a Path,
    /// A file's text, by its path in a declaration.
    pub read: &'a dyn Fn(&str) -> Option<String>,
}

/// `@kind/name` and `@android:kind/name`: whether the framework's, and which.
fn reference(value: &str) -> Option<(bool, ResourceRef)> {
    let value = value.strip_prefix('@')?.trim_start_matches('*');
    let (framework, value) = match value.strip_prefix("android:") {
        Some(rest) => (true, rest),
        None => (false, value),
    };
    let (kind, name) = value.split_once('/')?;
    Some((framework, ResourceRef::new(kind, name)))
}

/// `night` of `values-night`.
fn qualifiers(folder: &str) -> &str {
    folder.split_once('-').map_or("", |(_, q)| q)
}

impl ResourceDoc<'_> {
    /// The documentation of `r` (the framework's when `framework`), seen from
    /// the project file `from`. None for a resource AS has no renderer for
    /// (ids, layouts…) or one that isn't declared.
    pub fn render(&self, r: &ResourceRef, framework: bool, from: &str) -> Option<String> {
        if !matches!(&*r.kind, "string" | "dimen" | "integer" | "bool" | "style" | "array" | "color" | "drawable" | "mipmap") {
            return None;
        }
        let table = if framework { self.framework? } else { self.table };
        let current = from.split_once("/src/").map_or("", |(module, _)| module);
        let mut declarations: Vec<&Declaration> = table.declarations(r).iter().collect();
        declarations.sort_by_key(|d| {
            let set = doc::source_set(&d.path).filter(|_| !framework);
            let rank = set.map(|(module, set)| (module != current, module.to_owned(), match set { "debug" => 0, "main" => 1, _ => 2 }, set.to_owned()));
            (rank, doc::row_order(&d.folder).0, res::folder_order(&d.folder), d.line)
        });
        if declarations.is_empty() {
            return None;
        }
        let single = declarations.len() == 1;
        let rows: Vec<Row> = declarations
            .iter()
            .enumerate()
            .map(|(i, d)| {
                let set = doc::source_set(&d.path).filter(|_| !framework);
                let source = set.map(|(module, set)| {
                    let module = module.rsplit('/').next().filter(|m| !m.is_empty()).map(str::to_owned);
                    let module = module.unwrap_or_else(|| self.root.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default());
                    format!("{set} ({module})")
                });
                Row {
                    source,
                    selected: set.is_some_and(|(_, set)| matches!(set, "main" | "debug")),
                    configuration: doc::configuration_name(&d.folder),
                    // Only the first row shows how its value was reached.
                    value: self.value(r, framework, d, i == 0, single),
                }
            })
            .collect();
        Some(doc::layout(&rows))
    }

    /// One declaration's `values` entry.
    fn declared(&self, r: &ResourceRef, d: &Declaration) -> Option<Value> {
        res::values_folder(&d.path)
            .and_then(|_| (self.read)(&d.path))
            .and_then(|xml| doc::value_in(&xml, &r.kind, &r.name))
            .or_else(|| d.value.clone().map(Value::Text))
    }

    /// The declaration of a reference that `folder`'s configuration picks.
    fn pick(&self, framework: bool, r: &ResourceRef, folder: &str) -> Option<(bool, &Declaration)> {
        let table = if framework { self.framework? } else { self.table };
        let all = table.declarations(r);
        all.iter().find(|d| qualifiers(&d.folder) == qualifiers(folder)).or_else(|| all.first()).map(|d| (framework, d))
    }

    /// What a value leads to: each step's value (a file's path at a file),
    /// and the last reference's kind and declaration.
    fn resolve(&self, value: &str, framework: bool, folder: &str) -> (Vec<String>, Option<(bool, ResourceRef, &Declaration)>) {
        let mut steps = Vec::new();
        let mut last = None;
        let mut value = value.to_owned();
        let mut framework = framework;
        for _ in 0..DEPTH {
            let Some((android, r)) = reference(&value) else { break };
            let Some((in_framework, d)) = self.pick(framework || android, &r, folder) else { break };
            framework = in_framework;
            let next = match self.declared(&r, d) {
                Some(Value::Text(text)) => text,
                _ if res::values_folder(&d.path).is_none() => d.path.to_string(),
                _ => {
                    last = Some((framework, r, d));
                    break;
                }
            };
            last = Some((framework, r, d));
            steps.push(next.clone());
            value = next;
        }
        (steps, last)
    }

    fn value(&self, r: &ResourceRef, framework: bool, d: &Declaration, first: bool, single: bool) -> Vec<String> {
        let url = r.xml();
        match &*r.kind {
            "color" => self.color(&url, framework, d, r, first, single),
            "drawable" | "mipmap" => self.drawable(&url, framework, d, r, first, single),
            "style" => match self.declared(r, d) {
                Some(Value::Style { name, parent, items }) if first => self.style(&url, framework, &d.folder, name, parent, items),
                _ => vec![doc::escape(&url)],
            },
            "array" => match self.declared(r, d) {
                Some(Value::Array(items)) => {
                    let items: Vec<String> = items.into_iter().map(|v| self.resolve(&v, framework, &d.folder).0.pop().unwrap_or(v)).collect();
                    vec![doc::escape(&items.join(", "))]
                }
                _ => vec![doc::escape(&url)],
            },
            _ => {
                let Some(Value::Text(text)) = self.declared(r, d) else { return vec![doc::escape(&url)] };
                let (steps, _) = self.resolve(&text, framework, &d.folder);
                match steps.last() {
                    Some(_) if first => {
                        let mut all = vec![text];
                        all.extend(steps);
                        vec![doc::chain(&url, &all)]
                    }
                    resolved => resolved.unwrap_or(&text).split('\n').map(doc::escape).collect(),
                }
            }
        }
    }

    /// The colour `value` names.
    fn rgba(&self, value: &str, framework: bool, folder: &str) -> Option<u32> {
        let (steps, _) = self.resolve(value, framework, folder);
        res::parse_color(steps.last().map_or(value, String::as_str))
    }

    fn color(&self, url: &str, framework: bool, d: &Declaration, r: &ResourceRef, first: bool, single: bool) -> Vec<String> {
        // A `res/color` file: its states, each a small block.
        if res::values_folder(&d.path).is_none() {
            let states = (self.read)(&d.path).map(|xml| doc::color_states(&xml)).unwrap_or_default();
            if states.is_empty() {
                return vec![doc::escape(url)];
            }
            let blocks = states.into_iter().map(|(state, value, alpha)| {
                let block = match self.rgba(&value, framework, &d.folder) {
                    Some(c) => doc::swatch((c & !0xFF) | ((c & 0xFF) as f32 * alpha.clamp(0., 1.)) as u32, true),
                    None => doc::escape(&value),
                };
                format!("{block} {}", doc::escape(&state))
            });
            return if single { blocks.collect() } else { blocks.take(1).collect() };
        }
        let Some(Value::Text(text)) = self.declared(r, d) else { return vec![doc::escape(url)] };
        let (steps, _) = self.resolve(&text, framework, &d.folder);
        let last = steps.last().unwrap_or(&text);
        let mut out = vec![match res::parse_color(last) {
            Some(rgba) => doc::swatch(rgba, false),
            None => doc::escape(last),
        }];
        if first && !steps.is_empty() {
            let mut all = vec![text.clone()];
            all.extend(steps);
            out.push(doc::chain(url, &all));
        }
        out
    }

    fn drawable(&self, url: &str, framework: bool, d: &Declaration, r: &ResourceRef, first: bool, single: bool) -> Vec<String> {
        // An alias in a `values` file leads to the picture.
        if res::values_folder(&d.path).is_some() {
            let Some(Value::Text(text)) = self.declared(r, d) else { return vec![doc::escape(url)] };
            if let Some(rgba) = res::parse_color(&text) {
                return vec![doc::swatch(rgba, false)];
            }
            let (steps, last) = self.resolve(&text, framework, &d.folder);
            let mut out = match last {
                Some((framework, target, file)) if res::values_folder(&file.path).is_none() => self.drawable(&target.xml(), framework, file, &target, false, single),
                _ => match steps.last().and_then(|v| res::parse_color(v)) {
                    Some(rgba) => vec![doc::swatch(rgba, false)],
                    None => vec![doc::escape(&text)],
                },
            };
            if first {
                let mut all = vec![text];
                all.extend(steps);
                out.push(doc::chain(url, &all));
            }
            return out;
        }
        if d.path.ends_with(".xml") {
            return self.drawn(d, single).unwrap_or_else(|| vec![doc::escape(d.path.rsplit('/').next().unwrap_or(&d.path))]);
        }
        let file = Path::new(&*d.path);
        let file = if file.is_absolute() { file.to_path_buf() } else { self.root.join(file) };
        let Ok(bytes) = std::fs::read(file) else { return vec![doc::escape(url)] };
        let bitmap = drawable::Bitmap { bytes, density: drawable::Bitmap::density_of(&d.folder), nine_patch: d.path.ends_with(".9.png") };
        let Some((width, height)) = bitmap.pixels() else { return vec![doc::escape(url)] };
        let scale = (WIDEST / width.max(1) as f32).min(1.);
        let (w, h) = (width as f32 * scale, height as f32 * scale);
        let image = format!("<image width=\"{w}\" height=\"{h}\" href=\"{}\"/>", bitmap.data_uri());
        vec![doc::picture(url, w, h, &image), doc::escape(&doc::size_line(width, height, &d.folder))]
    }

    /// A drawable XML, drawn; a selector alone also lists its states.
    fn drawn(&self, d: &Declaration, single: bool) -> Option<Vec<String>> {
        let text = (self.read)(&d.path)?;
        if !drawable::is_previewable(&text) {
            return None;
        }
        with_lookup(self.table, self.root, |lookup| {
            if single {
                let states = drawable::states(&text, DRAWN / 2., lookup);
                if !states.is_empty() {
                    return Some(states.into_iter().map(|(state, svg)| format!("{} {}", doc::picture(&state, DRAWN / 2., DRAWN / 2., &svg), doc::escape(&state))).collect());
                }
            }
            let size = drawable::render(&text, 1., lookup).ok()?;
            let scale = DRAWN / size.width.max(size.height).max(1.);
            let image = drawable::render(&text, scale, lookup).ok()?;
            Some(vec![doc::picture(d.path.rsplit('/').next().unwrap_or(&d.path), image.width * scale, image.height * scale, &image.svg)])
        })
    }

    /// AS's `displayStyleValues`: the items, then each parent's that aren't
    /// overridden.
    fn style(&self, url: &str, mut framework: bool, folder: &str, name: String, parent: Option<String>, items: Vec<(String, String)>) -> Vec<String> {
        let mut out = vec![doc::escape(url), String::new(), format!("**{}**:", doc::escape(&name))];
        let mut seen: Vec<String> = Vec::new();
        let (mut parent, mut items) = (parent, items);
        for _ in 0..DEPTH {
            items.sort();
            for (attr, value) in items {
                if seen.contains(&attr) {
                    continue;
                }
                let mut line = format!("\u{a0}\u{a0}\u{a0}\u{a0}**{}** \\= {}", doc::escape(&attr), doc::escape(&value));
                let (steps, _) = self.resolve(&value, framework, folder);
                if let Some(last) = steps.last() {
                    match res::parse_color(last) {
                        Some(rgba) => line = format!("{line} {}", doc::swatch(rgba, true)),
                        None => line = format!("{line} \\=\\> {}", doc::escape(last.rsplit('/').next().unwrap_or(last))),
                    }
                }
                out.push(line);
                seen.push(attr);
            }
            let Some(named) = parent.take() else { break };
            let bare = named.trim_start_matches('@').trim_start_matches('?');
            let bare = bare.strip_prefix("style/").unwrap_or(bare);
            let (android, bare) = match bare.strip_prefix("android:") {
                Some(rest) => (true, rest.strip_prefix("style/").unwrap_or(rest)),
                None => (false, bare),
            };
            framework |= android;
            out.push(String::new());
            out.push(format!("Inherits from: {}:", doc::escape(&format!("@{}style/{bare}", if framework { "android:" } else { "" }))));
            let r = ResourceRef::new("style", bare);
            let Some((_, d)) = self.pick(framework, &r, folder) else { break };
            let Some(Value::Style { parent: next, items: more, .. }) = self.declared(&r, d) else { break };
            (parent, items) = (next, more);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::android_resources::ResourceSource;
    use std::collections::HashMap;

    struct Fake(Vec<Declaration>);
    impl ResourceSource for Fake {
        fn scan(&self) -> Vec<Declaration> {
            self.0.clone()
        }
    }

    fn render(files: &[(&str, &str)], kind: &str, name: &str) -> Option<String> {
        let declarations = files
            .iter()
            .flat_map(|(path, text)| {
                let folder: std::sync::Arc<str> = path.rsplit('/').nth(1).unwrap().into();
                let path: std::sync::Arc<str> = (*path).into();
                res::parse_values(text).into_iter().map(move |(resource, _, value)| Declaration { resource, path: path.clone(), folder: folder.clone(), line: 0, col: 0, value })
            })
            .collect();
        let table = ResourceTable::build(&Fake(declarations));
        let texts: HashMap<&str, &str> = files.iter().copied().collect();
        let read = |path: &str| texts.get(path).map(|t| t.to_string());
        ResourceDoc { table: &table, framework: None, root: Path::new("/p/Demo"), read: &read }.render(&ResourceRef::new(kind, name), false, "app/src/main/java/A.kt")
    }

    const STRINGS: &str = r#"<resources><string name="hello">Hello *you*</string><string name="alias">@string/hello</string></resources>"#;

    #[test]
    fn a_string_alone_is_its_value_and_a_reference_its_chain() {
        let files = [("app/src/main/res/values/strings.xml", STRINGS)];
        assert_eq!(render(&files, "string", "hello").unwrap(), "Hello \\*you\\*");
        assert_eq!(render(&files, "string", "alias").unwrap(), "\\@string\\/alias \\=\\> \\@string\\/hello \\=\\> Hello \\*you\\*");
        assert_eq!(render(&files, "string", "missing"), None);
        assert_eq!(render(&files, "id", "hello"), None);
    }

    #[test]
    fn lists_the_current_module_first_then_by_configuration() {
        let files = [
            ("lib/src/main/res/values/strings.xml", r#"<resources><string name="hello">lib</string></resources>"#),
            ("app/src/main/res/values-fr/strings.xml", r#"<resources><string name="hello">Salut</string></resources>"#),
            ("app/src/main/res/values/strings.xml", STRINGS),
        ];
        let shown = render(&files, "string", "hello").unwrap();
        let rows: Vec<&str> = shown.lines().skip(2).collect();
        assert_eq!(rows, ["| **main \\(app\\)** | Default | Hello \\*you\\* |", "|  | fr | Salut |", "| **main \\(lib\\)** | Default | ~~lib~~ |"]);
    }

    #[test]
    fn colors_follow_the_configuration_and_styles_list_their_parents() {
        let files = [
            ("app/src/main/res/values/colors.xml", r##"<resources><color name="a">@color/b</color><color name="b">#ff0000</color>
                <style name="Base"><item name="x">1dp</item><item name="y">2dp</item></style><style name="Base.Child"><item name="x">@color/b</item></style></resources>"##),
            ("app/src/main/res/values-night/colors.xml", r##"<resources><color name="b">#00ff00</color></resources>"##),
        ];
        let color = render(&files, "color", "a").unwrap();
        assert!(color.starts_with("<img src=\"data:"), "{color}");
        assert!(color.ends_with("\\@color\\/a \\=\\> \\@color\\/b \\=\\> \\#ff0000"), "{color}");
        let style = render(&files, "style", "Base_Child").unwrap();
        assert!(style.contains("**x** \\= \\@color\\/b <img "), "{style}");
        assert!(style.contains("Inherits from: \\@style\\/Base:"), "{style}");
        assert!(style.contains("**y** \\= 2dp") && !style.contains("**x** \\= 1dp"), "{style}");
    }
}
