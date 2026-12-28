//! Android view binding, whose classes are generated into `build/` and so
//! aren't indexed: `ActivityMainBinding` is `activity_main.xml`, and
//! `binding.titleText` the view with `android:id="@+id/title_text"` there, as
//! Android Studio navigates them.

use std::collections::HashSet;
use std::path::Path;

use super::nav::{Target, is_word_char, position};
use super::related::{layout_of_binding, resource_file, resource_files};
use super::store::ProjectIndex;

/// An `android:id` of a layout.
struct Id {
    /// As XML spells it, `title_text`.
    name: String,
    /// The byte of the name in the file.
    at: usize,
    /// The layout an `<include>` with this id brings in.
    include: Option<String>,
}

/// The binding's field for the id `name`: `title_text` is `titleText`.
fn field_name(name: &str) -> String {
    let mut out = String::new();
    for (i, part) in name.split('_').filter(|p| !p.is_empty()).enumerate() {
        let mut chars = part.chars();
        if let Some(first) = chars.next() {
            out.extend(if i == 0 { first.to_lowercase().collect::<Vec<_>>() } else { first.to_uppercase().collect() });
            out.push_str(chars.as_str());
        }
    }
    out
}

fn ids(layout: &str) -> Vec<Id> {
    layout
        .match_indices("android:id=\"@+id/")
        .map(|(i, marker)| {
            let at = i + marker.len();
            let name = layout[at..].split('"').next().unwrap_or("").to_owned();
            // The whole element, to see whether it includes a layout.
            let open = layout[..i].rfind('<').unwrap_or(0);
            let element = &layout[open..open + layout[open..].find('>').unwrap_or(layout.len() - open)];
            let include = element.starts_with("<include").then(|| element.split("layout=\"@layout/").nth(1)?.split('"').next().map(str::to_owned)).flatten();
            Id { name, at, include }
        })
        .collect()
}

fn word_around(text: &str, offset: usize) -> Option<std::ops::Range<usize>> {
    let start = text.get(..offset)?.rfind(|c: char| !is_word_char(c)).map_or(0, |i| i + text[i..].chars().next().map_or(1, char::len_utf8));
    let end = offset + text[offset..].find(|c: char| !is_word_char(c)).unwrap_or(text.len() - offset);
    (start < end).then_some(start..end)
}

/// The name before the `.`, `?.` or `!!.` in front of `start`.
fn qualifier(text: &str, start: usize) -> Option<std::ops::Range<usize>> {
    let before = text[..start].trim_end().strip_suffix('.')?;
    let before = before.strip_suffix('?').or_else(|| before.strip_suffix("!!")).unwrap_or(before).trim_end();
    word_around(before, before.len()).filter(|r| r.end == before.len())
}

/// Every `XxxBinding` the file names, as `Xxx`.
fn bindings_named(text: &str) -> Vec<&str> {
    let mut seen = HashSet::new();
    text.split(|c: char| !is_word_char(c))
        .filter_map(|w| w.strip_suffix("Binding"))
        .filter(|w| w.starts_with(char::is_uppercase) && !matches!(*w, "Data" | "ViewData") && seen.insert(*w))
        .collect()
}

/// The binding class (`Xxx` of `XxxBinding`) the variable or property `name`
/// is declared with in `text`.
fn declared_binding<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    let escaped = regex::escape(name);
    // `binding: XBinding`, `binding = XBinding.inflate(…)`,
    // `binding by viewBinding(XBinding::bind)`, Java's `XBinding binding`;
    // `_binding` behind a `binding` getter.
    let pattern = format!(
        r"(?:\b_?{escaped}\s*(?::|=)\s*(?:[a-z][\w]*\.)*([A-Z]\w*)Binding\b|\b_?{escaped}\s+by\s+[^\n]*?\b([A-Z]\w*)Binding\b|\b([A-Z]\w*)Binding\s+_?{escaped}\b)"
    );
    let found = regex::Regex::new(&pattern).ok()?.captures(text)?;
    found.iter().skip(1).flatten().next().map(|m| m.as_str())
}

/// Whether `text` writes a name like a binding class's, `XxxBinding`:
/// prose such as "Data Binding" is none.
fn names_a_binding(text: &str) -> bool {
    text.match_indices("Binding").any(|(at, word)| {
        let start = text[..at].char_indices().rev().take_while(|(_, c)| is_word_char(*c)).last().map_or(at, |(i, _)| i);
        start < at && text[start..].starts_with(char::is_uppercase) && !text[at + word.len()..].starts_with(is_word_char)
    })
}

/// The layout `binding` (`Xxx`) is generated from, and its variants.
fn layouts<'a>(index: &'a ProjectIndex, root: &Path, from: &str, layout: &str) -> Vec<&'a str> {
    resource_files(index, root, from, "layout", layout)
}

/// The layout whose binding the receiver at `range` is: a variable declared
/// as one, or an `<include>`'s field of another's.
fn receiver_layout(index: &ProjectIndex, root: &Path, path: &str, text: &str, range: std::ops::Range<usize>, depth: usize) -> Option<String> {
    let name = &text[range.clone()];
    if let Some(binding) = super::file_facts::binding(text, name, || declared_binding(text, name).map(str::to_owned)) {
        return Some(layout_of_binding(&binding));
    }
    if depth >= 4 {
        return None;
    }
    let outer = receiver_layout(index, root, path, text, qualifier(text, range.start)?, depth + 1)?;
    layouts(index, root, path, &outer).into_iter().find_map(|file| ids(&index.read_text(file)?).into_iter().find(|id| field_name(&id.name) == name)?.include)
}

fn file_target(file: &str) -> Target {
    let mut parts = file.rsplit('/');
    let name = parts.next().unwrap_or(file).to_owned();
    Target { path: file.to_owned(), line: 0, col: 0, name, label: "layout · XML".into(), container: parts.next().map(str::to_owned) }
}

/// Where the view `field` of the binding of `layout` is declared.
fn views(index: &ProjectIndex, root: &Path, path: &str, layout: &str, field: &str) -> Vec<(String, Target)> {
    let mut out = Vec::new();
    for file in layouts(index, root, path, layout) {
        let Some(source) = index.read_text(file) else { continue };
        if field == "root" {
            out.push((String::new(), file_target(file)));
            continue;
        }
        for id in ids(&source).into_iter().filter(|id| field_name(&id.name) == field) {
            let (line, col) = position(&source, id.at);
            let folder = file.rsplit('/').nth(1).unwrap_or("").to_owned();
            out.push((id.name.clone(), Target { path: file.to_owned(), line, col, name: id.name, label: folder.clone(), container: Some(folder) }));
        }
    }
    out
}

/// What the name at `offset` of a Java or Kotlin file is when a binding
/// tells: the id (as XML spells it, empty for a layout itself) and where to
/// go. `bare` also looks at names without a receiver, as in
/// `with(binding) { titleText }`: for when nothing else declares them.
pub fn at(index: &ProjectIndex, path: &str, text: &str, offset: usize, bare: bool) -> Vec<(String, Target)> {
    // Most files have no binding class: asked for every name, so told fast.
    if !super::file_facts::names_binding(text, || names_a_binding(text)) {
        return Vec::new();
    }
    let root = index.root.clone();
    let Some(range) = word_around(text, offset) else { return Vec::new() };
    let word = &text[range.clone()];
    // The binding class itself.
    if let Some(binding) = word.strip_suffix("Binding").filter(|b| b.starts_with(char::is_uppercase)) {
        if index.symbols_named(word).next().is_some() {
            return Vec::new();
        }
        return layouts(index, &root, path, &layout_of_binding(binding)).into_iter().map(|f| (String::new(), file_target(f))).collect();
    }
    match qualifier(text, range.start) {
        Some(receiver) => receiver_layout(index, &root, path, text, receiver, 0).map_or_else(Vec::new, |layout| views(index, &root, path, &layout, word)),
        None if bare && !text[..range.start].trim_end().ends_with('.') => {
            bindings_named(text).into_iter().flat_map(|b| views(index, &root, path, &layout_of_binding(b), word)).collect()
        }
        None => Vec::new(),
    }
}

/// The code using the views with the id `name` through their bindings:
/// (path, line, column, the line).
pub fn usages(index: &ProjectIndex, root: &Path, name: &str, declarations: &[&str]) -> Vec<(String, u32, u32, String)> {
    let field = field_name(name);
    let layouts_of: HashSet<&str> = declarations.iter().filter_map(|f| resource_file(f).filter(|(kind, _)| *kind == "layout").map(|(_, n)| n)).collect();
    if layouts_of.is_empty() {
        return Vec::new();
    }
    let mut command = crate::git::git_process();
    command.args(["grep", "-n", "-w", "-F", "--untracked", "--exclude-standard", "-e", &field, "--", "*.kt", "*.java"]);
    let output = command.current_dir(root).output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
    let mut out = Vec::new();
    let mut read: Option<(String, Option<String>)> = None;
    for line in output.lines() {
        let mut parts = line.splitn(3, ':');
        let (Some(file), Some(number), Some(_)) = (parts.next(), parts.next(), parts.next()) else { continue };
        let Ok(number) = number.parse::<u32>().map(|n| n.saturating_sub(1)) else { continue };
        if read.as_ref().is_none_or(|(f, _)| f != file) {
            read = Some((file.to_owned(), index.read_text(file).filter(|t| t.contains("Binding"))));
        }
        let Some((_, Some(text))) = &read else { continue };
        let Some(start) = crate::domain::rename::offset_of(text, number, 0) else { continue };
        let row = text[start..].split('\n').next().unwrap_or("");
        let Some(found) = row.match_indices(&field).map(|(i, _)| i).find(|&i| {
            let whole = !row[..i].chars().next_back().is_some_and(is_word_char) && !row[i + field.len()..].chars().next().is_some_and(is_word_char);
            whole && at(index, file, text, start + i, true).iter().any(|(id, t)| id == name && resource_file(&t.path).is_some_and(|(_, n)| layouts_of.contains(n)))
        }) else { continue };
        let col = row[..found].encode_utf16().count() as u32;
        out.push((file.to_owned(), number, col, row.trim().to_owned()));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prose_names_no_binding_class() {
        assert!(!names_a_binding("val text = \"Data Binding layout\" // Binding\nfun rebindings() {}\nval keyBinding = 1"));
        assert!(!names_a_binding("class Bindings(val b: BindingAdapter)"));
        assert!(names_a_binding("val b: ActivityMainBinding"));
        assert!(names_a_binding("Data Binding: FragBinding.inflate(inflater)"));
    }

    const LAYOUT: &str = "<LinearLayout>\n  <TextView android:id=\"@+id/title_text\" />\n  <include android:id=\"@+id/bar\" layout=\"@layout/view_bar\" />\n</LinearLayout>\n";
    const BAR: &str = "<FrameLayout>\n  <Button\n      android:id=\"@+id/closeButton\" />\n</FrameLayout>\n";
    const CODE: &str = "package app\n\nclass MainActivity : Activity() {\n    private lateinit var binding: ActivityMainBinding\n    fun show() {\n        binding = ActivityMainBinding.inflate(layoutInflater)\n        binding.titleText.text = \"\"\n        binding.bar.closeButton.hide()\n        with(binding) { titleText.show() }\n        other.titleText = 1\n        setContentView(binding.root)\n    }\n}\n";

    #[test]
    fn follows_bindings_into_their_layouts() {
        let (dir, index) = crate::index::nav::tests::project(&[
            ("src/main/java/app/MainActivity.kt", CODE),
            ("src/main/res/layout/activity_main.xml", LAYOUT),
            ("src/main/res/layout/view_bar.xml", BAR),
        ]);
        let path = "src/main/java/app/MainActivity.kt";
        let go = |needle: &str, bare: bool| at(&index, path, CODE, CODE.find(needle).unwrap() + needle.len() - 1, bare).into_iter().map(|(_, t)| format!("{}:{}", t.path.rsplit('/').next().unwrap(), t.line)).collect::<Vec<_>>();
        assert_eq!(go("ActivityMainBinding.i", false), Vec::<String>::new(), "the word at `inflate` is no binding");
        assert_eq!(go("= ActivityMainBinding", false), ["activity_main.xml:0"]);
        assert_eq!(go("binding.titleText", false), ["activity_main.xml:1"]);
        assert_eq!(go("binding.bar.closeButton", false), ["view_bar.xml:2"]);
        assert_eq!(go("(binding.root", false), ["activity_main.xml:0"]);
        assert_eq!(go("other.titleText", false), Vec::<String>::new(), "not a binding");
        assert_eq!(go("{ titleText", true), ["activity_main.xml:1"]);
        let found: Vec<u32> = usages(&index, &dir, "title_text", &["src/main/res/layout/activity_main.xml"]).into_iter().map(|u| u.1).collect();
        assert_eq!(found, [6, 8]);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn finds_how_the_binding_is_declared() {
        for code in ["val b: ActivityMainBinding", "b = ActivityMainBinding.inflate(x)", "private val b by viewBinding(ActivityMainBinding::bind)", "private var _b: ActivityMainBinding? = null", "ActivityMainBinding b;"] {
            assert_eq!(declared_binding(code, "b"), Some("ActivityMain"), "{code}");
        }
        assert_eq!(field_name("title_text"), "titleText");
        assert_eq!(field_name("closeButton"), "closeButton");
    }
}
