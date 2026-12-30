//! The Project window's New › Kotlin Class/File, Java Class and Android
//! resource files: which a folder offers, and the file each writes
//! (IntelliJ's `fileTemplates/internal`, Android Studio's resource files).

use crate::domain::move_code::folder_package;

/// What New can create from a template.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NewKind {
    Kotlin,
    Java,
    LayoutResource,
    ValuesResource,
    DrawableResource,
}

impl NewKind {
    /// The menu item.
    pub fn label(self) -> &'static str {
        match self {
            NewKind::Kotlin => "Kotlin Class/File",
            NewKind::Java => "Java Class",
            NewKind::LayoutResource => "Layout Resource File",
            NewKind::ValuesResource => "Values Resource File",
            NewKind::DrawableResource => "Drawable Resource File",
        }
    }

    pub fn title(self) -> String {
        format!("New {}", self.label())
    }

    /// What the dialog lists below the name: the kinds of declaration
    /// (`NewKotlinFileAction`), or a resource file's root element. Empty
    /// when there's no choice.
    pub fn choices(self) -> &'static [&'static str] {
        match self {
            NewKind::Kotlin => &["Class", "File", "Interface", "Sealed interface", "Data class", "Enum class", "Sealed class", "Annotation", "Object"],
            NewKind::Java => &["Class", "Interface", "Record", "Enum", "Annotation"],
            NewKind::LayoutResource => &["LinearLayout", "androidx.constraintlayout.widget.ConstraintLayout", "FrameLayout", "RelativeLayout"],
            NewKind::DrawableResource => &["selector", "shape", "layer-list", "vector"],
            NewKind::ValuesResource => &[],
        }
    }

    /// The folder of `res` its files go to; none for a source file.
    fn resource_folder(self) -> Option<&'static str> {
        match self {
            NewKind::Kotlin | NewKind::Java => None,
            NewKind::LayoutResource => Some("layout"),
            NewKind::ValuesResource => Some("values"),
            NewKind::DrawableResource => Some("drawable"),
        }
    }

    fn extension(self) -> &'static str {
        match self {
            NewKind::Kotlin => "kt",
            NewKind::Java => "java",
            _ => "xml",
        }
    }
}

/// What New offers in the project-relative folder `dir`.
pub fn offered(dir: &str) -> Vec<NewKind> {
    let parts: Vec<&str> = dir.split('/').collect();
    // `src/<source set>/…`
    let Some(src) = parts.iter().position(|p| *p == "src") else { return Vec::new() };
    let inside = &parts[(src + 2).min(parts.len())..];
    match inside {
        ["res"] => vec![NewKind::LayoutResource, NewKind::ValuesResource, NewKind::DrawableResource],
        ["res", folder, ..] => match folder.split('-').next().unwrap_or_default() {
            "layout" => vec![NewKind::LayoutResource],
            "values" => vec![NewKind::ValuesResource],
            "drawable" => vec![NewKind::DrawableResource],
            _ => Vec::new(),
        },
        ["assets" | "resources" | "jniLibs" | "aidl", ..] => Vec::new(),
        _ => vec![NewKind::Kotlin, NewKind::Java],
    }
}

/// The file New writes.
#[derive(Debug, PartialEq, Eq)]
pub struct NewFile {
    /// Below the folder New was used in; a qualified name's packages are
    /// folders.
    pub path: String,
    pub text: String,
    /// The byte offset of the caret.
    pub caret: usize,
}

/// `name` as typed in the dialog, to be created in the project-relative
/// folder `dir` with the `choice`th of [`NewKind::choices`]; the dialog's
/// error for a name that can't be.
pub fn new_file(kind: NewKind, choice: usize, name: &str, dir: &str) -> Result<NewFile, String> {
    let Some(folder) = kind.resource_folder() else {
        return source(kind, choice, name, &folder_package(dir).unwrap_or_default());
    };
    let mut file = resource(kind, choice, name)?;
    // In `res` itself the file goes to its type's folder.
    if dir.rsplit('/').next() == Some("res") {
        file.path = format!("{folder}/{}", file.path);
    }
    Ok(file)
}

fn source(kind: NewKind, choice: usize, name: &str, package: &str) -> Result<NewFile, String> {
    let name = name.trim();
    let extension = kind.extension();
    let name = name.strip_suffix(&format!(".{extension}")).unwrap_or(name);
    if name.is_empty() {
        return Err("Name can't be empty".to_owned());
    }
    let parts: Vec<&str> = name.split(['.', '/']).map(str::trim).collect();
    if parts.iter().any(|p| p.is_empty()) {
        return Err("Name can't have empty parts".to_owned());
    }
    // `a.b.Name`: the last capitalized part and what follows name the file.
    let at = parts.iter().rposition(|p| p.starts_with(char::is_uppercase)).unwrap_or(parts.len() - 1);
    let (folders, file) = parts.split_at(at);
    let file = file.join(".");
    let class = file.split('.').next().unwrap_or(&file).to_owned();
    let what = NewKind::choices(kind).get(choice).copied().unwrap_or("Class");
    let is_file = kind == NewKind::Kotlin && what == "File";
    let identifier = |s: &str| s.starts_with(|c: char| c.is_alphabetic() || c == '_' || c == '$') && s.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '$');
    if parts.iter().any(|p| p.chars().all(|c| c == '_')) {
        return Err("Name can't consist of underscores only".to_owned());
    }
    if folders.iter().any(|p| !identifier(p)) || kind == NewKind::Java && !identifier(&file) || file.contains(['\\', ':']) {
        return Err(format!("'{name}' is not a valid name"));
    }
    let package = folders.iter().fold(package.to_owned(), |p, f| if p.is_empty() { (*f).to_owned() } else { format!("{p}.{f}") });
    // A Kotlin name that isn't an identifier is written in backticks.
    let class = if kind == NewKind::Kotlin && !identifier(&class) { format!("`{class}`") } else { class };
    let end = if kind == NewKind::Java { ";" } else { "" };
    let mut text = if package.is_empty() { String::new() } else { format!("package {package}{end}\n\n") };
    let (head, tail) = match (kind, what) {
        (NewKind::Java, "Interface") => ("public interface ", " {\n}\n"),
        (NewKind::Java, "Record") => ("public record ", "() {\n}\n"),
        (NewKind::Java, "Enum") => ("public enum ", " {\n}\n"),
        (NewKind::Java, "Annotation") => ("public @interface ", " {\n}\n"),
        (NewKind::Java, _) => ("public class ", " {\n}\n"),
        (_, "Interface") => ("interface ", " {\n}\n"),
        (_, "Sealed interface") => ("sealed interface ", "\n"),
        (_, "Data class") => ("data class ", "()\n"),
        (_, "Enum class") => ("enum class ", " {\n}\n"),
        (_, "Sealed class") => ("sealed class ", "\n"),
        (_, "Annotation") => ("annotation class ", "()\n"),
        (_, "Object") => ("object ", " {\n}\n"),
        _ => ("class ", " {\n}\n"),
    };
    let caret;
    if is_file {
        caret = text.len();
    } else {
        text.push_str(head);
        text.push_str(&class);
        // After the name; a data class's and a record's parameters.
        caret = text.len() + usize::from(matches!(what, "Data class" | "Record"));
        text.push_str(tail);
    }
    let path = folders.iter().map(|f| format!("{f}/")).collect::<String>() + &file + "." + extension;
    Ok(NewFile { path, text, caret })
}

fn resource(kind: NewKind, choice: usize, name: &str) -> Result<NewFile, String> {
    let name = name.trim();
    let name = name.strip_suffix(".xml").unwrap_or(name);
    if name.is_empty() {
        return Err("Name can't be empty".to_owned());
    }
    // A values file's name isn't a resource's; the others are.
    let allowed = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_';
    if kind != NewKind::ValuesResource {
        if let Some(c) = name.chars().find(|&c| !allowed(c)) {
            return Err(format!("'{c}' is not a valid file-based resource name character: File-based resource names must contain only lowercase a-z, 0-9, or underscore"));
        }
        if !name.starts_with(|c: char| c.is_ascii_lowercase()) {
            return Err("File-based resource names must start with a letter".to_owned());
        }
    } else if name.contains(['/', '\\', ':']) {
        return Err(format!("'{name}' is not a valid name"));
    }
    const HEAD: &str = "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n";
    const ANDROID: &str = "xmlns:android=\"http://schemas.android.com/apk/res/android\"";
    let root = kind.choices().get(choice).copied().unwrap_or_default();
    let (before, after) = match kind {
        NewKind::LayoutResource => {
            let orientation = if root == "LinearLayout" { "\n    android:orientation=\"vertical\"" } else { "" };
            (format!("{HEAD}<{root} {ANDROID}{orientation}\n    android:layout_width=\"match_parent\"\n    android:layout_height=\"match_parent\">\n    "), format!("\n</{root}>\n"))
        }
        NewKind::DrawableResource if root == "vector" => (
            format!("{HEAD}<vector {ANDROID}\n    android:width=\"24dp\"\n    android:height=\"24dp\"\n    android:viewportWidth=\"24\"\n    android:viewportHeight=\"24\">\n    "),
            "\n</vector>\n".to_owned(),
        ),
        NewKind::DrawableResource => (format!("{HEAD}<{root} {ANDROID}>\n    "), format!("\n</{root}>\n")),
        _ => (format!("{HEAD}<resources>\n    "), "\n</resources>\n".to_owned()),
    };
    let caret = before.len();
    Ok(NewFile { path: format!("{name}.xml"), text: before + &after, caret })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folders_offer_what_they_hold() {
        for dir in ["app/src/main/java", "app/src/main/java/a/b", "app/src/test/kotlin/a", "app/src/main"] {
            assert_eq!(offered(dir), [NewKind::Kotlin, NewKind::Java], "{dir}");
        }
        assert_eq!(offered("app/src/main/res").len(), 3);
        assert_eq!(offered("app/src/main/res/layout-land"), [NewKind::LayoutResource]);
        assert_eq!(offered("app/src/debug/res/values-night"), [NewKind::ValuesResource]);
        for dir in ["app", "gradle", "app/src/main/assets", "app/src/main/res/raw"] {
            assert!(offered(dir).is_empty(), "{dir}");
        }
    }

    #[test]
    fn writes_sources_from_the_templates() {
        let of = |kind: NewKind, what: &str, name: &str| new_file(kind, kind.choices().iter().position(|c| *c == what).unwrap(), name, "app/src/main/java/a/b").unwrap();
        let class = of(NewKind::Kotlin, "Class", "Foo");
        assert_eq!((class.path.as_str(), class.text.as_str()), ("Foo.kt", "package a.b\n\nclass Foo {\n}\n"));
        assert_eq!(&class.text[..class.caret], "package a.b\n\nclass Foo");
        let data = of(NewKind::Kotlin, "Data class", "ui.State.kt");
        assert_eq!((data.path.as_str(), data.text.as_str()), ("ui/State.kt", "package a.b.ui\n\ndata class State()\n"));
        assert!(data.text[..data.caret].ends_with("State("));
        let file = of(NewKind::Kotlin, "File", "Foo.ext");
        assert_eq!((file.path.as_str(), file.text.as_str()), ("Foo.ext.kt", "package a.b\n\n"));
        let java = of(NewKind::Java, "Interface", "x/Y");
        assert_eq!((java.path.as_str(), java.text.as_str()), ("x/Y.java", "package a.b.x;\n\npublic interface Y {\n}\n"));
        assert!(new_file(NewKind::Java, 0, "a b", "").is_err());
        assert!(new_file(NewKind::Kotlin, 0, "a..B", "").is_err());
        assert_eq!(new_file(NewKind::Kotlin, 8, "main", "").unwrap().text, "object main {\n}\n");
    }

    #[test]
    fn writes_resource_files() {
        let layout = new_file(NewKind::LayoutResource, 0, "item_row", "app/src/main/res").unwrap();
        assert_eq!(layout.path, "layout/item_row.xml");
        assert_eq!(new_file(NewKind::LayoutResource, 0, "item_row", "app/src/main/res/layout-land").unwrap().path, "item_row.xml");
        assert!(layout.text.contains("<LinearLayout xmlns:android") && layout.text.ends_with("</LinearLayout>\n"));
        assert!(layout.text[..layout.caret].ends_with("\n    "));
        assert!(new_file(NewKind::LayoutResource, 0, "Item", "").is_err());
        assert!(new_file(NewKind::DrawableResource, 0, "1x", "").is_err());
        assert!(new_file(NewKind::ValuesResource, 0, "Dimens", "").unwrap().text.contains("<resources>"));
    }
}
