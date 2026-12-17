//! The Translations Editor's table, as Android Studio builds it: every
//! `<string>` key of the project's res folders (a row per key and folder)
//! with its default value and each locale's
//! translation, and the edits it makes to the values files (a translation
//! set or cleared, a key added or removed, Untranslatable, a locale added).

use std::collections::BTreeMap;

use crate::domain::translations::{self as tr, Locale};

pub use crate::domain::translations::ResFiles;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub key: String,
    /// The res folder it is in: an index into the folders loaded.
    pub folder: usize,
    pub translatable: bool,
    pub default: Option<String>,
    /// The translation in each of the table's locales.
    pub values: Vec<Option<String>>,
}

impl Row {
    /// A translatable key without this locale's translation: red.
    pub fn missing(&self, locale: usize) -> bool {
        self.translatable && self.values.get(locale).is_some_and(Option::is_none)
    }

    pub fn needs_translation(&self) -> bool {
        (0..self.values.len()).any(|l| self.missing(l))
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Table {
    /// Sorted by label, as the columns are.
    pub locales: Vec<Locale>,
    /// Sorted by key, then folder.
    pub rows: Vec<Row>,
}

/// Reads the folder's strings into the table.
pub fn load(files: &dyn ResFiles) -> Table {
    load_many(&[files])
}

/// Reads several res folders' strings into one table: the locales of
/// them all, a row per key and folder.
pub fn load_many(folders: &[&dyn ResFiles]) -> Table {
    let tables: Vec<Table> = folders.iter().map(|f| load_one(*f)).collect();
    let mut locales: Vec<Locale> = tables.iter().flat_map(|t| t.locales.iter().cloned()).collect();
    locales.sort_by_key(|l| l.label());
    locales.dedup();
    let mut rows: Vec<Row> = Vec::new();
    for (folder, table) in tables.into_iter().enumerate() {
        for row in table.rows {
            let values = locales.iter().map(|l| table.locales.iter().position(|t| t == l).and_then(|i| row.values[i].clone())).collect();
            rows.push(Row { folder, values, ..row });
        }
    }
    rows.sort_by(|a, b| a.key.cmp(&b.key).then(a.folder.cmp(&b.folder)));
    Table { locales, rows }
}

fn load_one(files: &dyn ResFiles) -> Table {
    let mut defaults: BTreeMap<String, (String, bool)> = BTreeMap::new();
    let mut translations: BTreeMap<Locale, BTreeMap<String, String>> = BTreeMap::new();
    for (folder, file) in files.values_files() {
        let locale = Locale::of_folder(&folder);
        if locale.is_none() && folder != "values" {
            continue;
        }
        let Some(text) = files.read(&folder, &file) else { continue };
        for e in tr::parse_strings(&text) {
            match &locale {
                None => {
                    defaults.entry(e.name).or_insert((e.value, e.translatable));
                }
                Some(locale) => {
                    translations.entry(locale.clone()).or_default().entry(e.name).or_insert(e.value);
                }
            }
        }
    }
    let mut locales: Vec<Locale> = translations.keys().cloned().collect();
    locales.sort_by_key(|l| l.label());
    let mut keys: Vec<String> = defaults.keys().cloned().collect();
    for map in translations.values() {
        keys.extend(map.keys().filter(|k| !defaults.contains_key(*k)).cloned());
    }
    keys.sort();
    keys.dedup();
    let rows = keys
        .into_iter()
        .map(|key| {
            let (default, translatable) = match defaults.get(&key) {
                Some((value, translatable)) => (Some(value.clone()), *translatable),
                None => (None, true),
            };
            let values = locales.iter().map(|l| translations.get(l).and_then(|m| m.get(&key)).cloned()).collect();
            Row { key, folder: 0, translatable, default, values }
        })
        .collect();
    Table { locales, rows }
}

/// The file of a folder that declares a key.
fn file_with(files: &dyn ResFiles, folder: &str, key: &str) -> Option<String> {
    files.values_files().into_iter().filter(|(f, _)| f == folder).map(|(_, file)| file).find(|file| files.read(folder, file).is_some_and(|text| tr::parse_strings(&text).iter().any(|e| e.name == key)))
}

/// The folder a column (none: Default Value) writes to: the one it was
/// read from when there is one.
fn folder_of(files: &dyn ResFiles, locale: Option<&Locale>) -> String {
    let Some(locale) = locale else { return "values".into() };
    let mut existing: Vec<String> = files.values_files().into_iter().map(|(f, _)| f).filter(|f| Locale::of_folder(f).as_ref() == Some(locale)).collect();
    existing.sort_by_key(|f| f.len());
    existing.into_iter().next().unwrap_or_else(|| locale.folder())
}

/// Go to Declaration: where a cell's `<string>` is, as its folder, file
/// and 0-based line and UTF-16 column; the Default Value's (no locale)
/// is in `values`.
pub fn declaration(files: &dyn ResFiles, key: &str, locale: Option<&Locale>) -> Option<(String, String, u32, u32)> {
    let folder = folder_of(files, locale);
    let file = file_with(files, &folder, key)?;
    let text = files.read(&folder, &file)?;
    let at = tr::parse_strings(&text).into_iter().find(|e| e.name == key)?.range.start;
    let line_start = text[..at].rfind('\n').map_or(0, |i| i + 1);
    Some((folder, file, text[..at].matches('\n').count() as u32, text[line_start..at].encode_utf16().count() as u32))
}

/// A cell edited: the value written where the key is (else into the
/// folder's `strings.xml`); an empty translation is removed, as Android
/// Studio does.
pub fn set_value(files: &dyn ResFiles, key: &str, locale: Option<&Locale>, value: &str) -> Result<(), String> {
    let folder = folder_of(files, locale);
    let found = file_with(files, &folder, key);
    if value.is_empty() && locale.is_some() {
        let Some(file) = found else { return Ok(()) };
        let text = files.read(&folder, &file).unwrap_or_default();
        return files.write(&folder, &file, &tr::remove_string(&text, key));
    }
    let file = found.unwrap_or_else(|| "strings.xml".to_owned());
    let text = files.read(&folder, &file);
    let new = match text {
        Some(text) => tr::set_string(&text, key, value),
        None => tr::set_string(&tr::new_values_file("").replace("    \n", ""), key, value),
    };
    files.write(&folder, &file, &new)
}

/// Add Key: the default value in the folder's `strings.xml`.
pub fn add_key(files: &dyn ResFiles, key: &str, default: &str) -> Result<(), String> {
    let existing = load(files);
    let keys: Vec<&str> = existing.rows.iter().map(|r| r.key.as_str()).collect();
    tr::check_key(key, &keys)?;
    set_value(files, key, None, default)
}

/// The Extract Resource dialog's check of a new string's name, with
/// Android Studio's messages.
pub fn check_resource_name(files: &dyn ResFiles, name: &str) -> Result<(), String> {
    if name.is_empty() {
        return Err("Enter a new name".into());
    }
    if let Some(c) = name.chars().find(|c| !(c.is_ascii_alphanumeric() || *c == '_' || *c == '.')) {
        return Err(format!("'{c}' is not a valid resource name character"));
    }
    if name.starts_with(|c: char| c.is_ascii_digit()) {
        return Err("The resource name must start with a letter".into());
    }
    if load(files).rows.iter().any(|r| r.key == name) {
        return Err(format!("{name} already exists"));
    }
    Ok(())
}

/// A name not yet taken: `base`, else `base_2`, `base_3`…
pub fn unique_name(files: &dyn ResFiles, base: &str) -> String {
    if base.is_empty() {
        return String::new();
    }
    let table = load(files);
    let taken = |n: &str| table.rows.iter().any(|r| r.key == n);
    (1..).map(|i| if i == 1 { base.to_owned() } else { format!("{base}_{i}") }).find(|n| !taken(n)).unwrap()
}

/// Extract string resource: `<string name="…">` with the value, added
/// to `file` in each of `folders` (created when missing).
pub fn extract_string(files: &dyn ResFiles, folders: &[String], file: &str, name: &str, value: &str) -> Result<(), String> {
    check_resource_name(files, name)?;
    if folders.is_empty() {
        return Err("Choose a directory to create the resource in".into());
    }
    if !file.ends_with(".xml") || file.contains(['/', '\\']) {
        return Err(format!("{file} is not a values file name"));
    }
    for folder in folders {
        let text = files.read(folder, file).unwrap_or_else(|| tr::new_values_file("").replace("    \n", ""));
        files.write(folder, file, &tr::set_string(&text, name, value))?;
    }
    Ok(())
}

/// Remove Keys: from every values folder.
pub fn remove_keys(files: &dyn ResFiles, keys: &[String]) -> Result<(), String> {
    for (folder, file) in files.values_files() {
        let Some(text) = files.read(&folder, &file) else { continue };
        let new = keys.iter().fold(text.clone(), |t, k| tr::remove_string(&t, k));
        if new != text {
            files.write(&folder, &file, &new)?;
        }
    }
    Ok(())
}

/// The Untranslatable checkbox, on the default string.
pub fn set_translatable(files: &dyn ResFiles, key: &str, translatable: bool) -> Result<(), String> {
    let Some(file) = file_with(files, "values", key) else { return Err(format!("'{key}' has no default value")) };
    let text = files.read("values", &file).unwrap_or_default();
    files.write("values", &file, &tr::set_translatable(&text, key, translatable))
}

/// Add Locale: the folder with one string so it isn't empty, as Android
/// Studio adds `app_name` (else the first translatable key) with its
/// default value; an untranslatable `app_name` isn't copied.
pub fn add_locale(files: &dyn ResFiles, locale: &Locale) -> Result<(), String> {
    let table = load(files);
    if table.locales.contains(locale) {
        return Ok(());
    }
    let seed = table.rows.iter().find(|r| r.key == "app_name" && r.translatable && r.default.is_some()).or_else(|| table.rows.iter().find(|r| r.translatable && r.default.is_some()));
    let Some(row) = seed else { return Err("There are no strings to translate".into()) };
    let element = format!("<string name=\"{}\">{}</string>", row.key, tr::escape(row.default.as_deref().unwrap_or("")));
    files.write(&locale.folder(), "strings.xml", &tr::new_values_file(&element))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[derive(Default)]
    struct Fake(RefCell<BTreeMap<(String, String), String>>);

    impl Fake {
        fn with(files: &[(&str, &str, &str)]) -> Self {
            let fake = Fake::default();
            for (folder, file, text) in files {
                fake.0.borrow_mut().insert((folder.to_string(), file.to_string()), text.to_string());
            }
            fake
        }
        fn text(&self, folder: &str, file: &str) -> String {
            self.0.borrow().get(&(folder.into(), file.into())).cloned().unwrap_or_default()
        }
    }

    impl ResFiles for Fake {
        fn values_files(&self) -> Vec<(String, String)> {
            self.0.borrow().keys().cloned().collect()
        }
        fn read(&self, folder: &str, file: &str) -> Option<String> {
            self.0.borrow().get(&(folder.into(), file.into())).cloned()
        }
        fn write(&self, folder: &str, file: &str, text: &str) -> Result<(), String> {
            self.0.borrow_mut().insert((folder.into(), file.into()), text.into());
            Ok(())
        }
    }

    fn file(body: &str) -> String {
        tr::new_values_file(body)
    }

    fn project() -> Fake {
        Fake::with(&[
            ("values", "strings.xml", &file("<string name=\"app_name\" translatable=\"false\">Calc</string>\n    <string name=\"hello\">Hello</string>\n    <string name=\"bye\">Bye</string>")),
            ("values", "colors.xml", &file("<color name=\"red\">#f00</color>")),
            ("values-fr", "strings.xml", &file("<string name=\"hello\">Bonjour</string>")),
            ("values-zh-rCN", "strings.xml", &file("<string name=\"hello\">你好</string>\n    <string name=\"bye\">再见</string>\n    <string name=\"extra\">多</string>")),
            ("values-night", "strings.xml", &file("<string name=\"night\">x</string>")),
        ])
    }

    #[test]
    fn loads_the_table() {
        let table = load(&project());
        let labels: Vec<String> = table.locales.iter().map(Locale::label).collect();
        assert_eq!(labels, ["Chinese (zh) in China (CN)", "French (fr)"]);
        let keys: Vec<&str> = table.rows.iter().map(|r| r.key.as_str()).collect();
        assert_eq!(keys, ["app_name", "bye", "extra", "hello"]);
        let bye = &table.rows[1];
        assert_eq!((bye.default.as_deref(), bye.values.clone()), (Some("Bye"), vec![Some("再见".to_owned()), None]));
        assert!(bye.missing(1) && !bye.missing(0) && bye.needs_translation());
        // Untranslatable keys need nothing.
        assert!(!table.rows[0].needs_translation());
        // A translation without a default.
        assert_eq!(table.rows[2].default, None);
    }

    #[test]
    fn merges_res_folders() {
        let main = project();
        let lib = Fake::with(&[
            ("values", "strings.xml", &file("<string name=\"hello\">Hello lib</string>\n    <string name=\"lib\">Lib</string>")),
            ("values-de", "strings.xml", &file("<string name=\"lib\">Bibliothek</string>")),
        ]);
        let table = load_many(&[&main, &lib]);
        let labels: Vec<String> = table.locales.iter().map(Locale::label).collect();
        assert_eq!(labels, ["Chinese (zh) in China (CN)", "French (fr)", "German (de)"]);
        let rows: Vec<(&str, usize)> = table.rows.iter().map(|r| (r.key.as_str(), r.folder)).collect();
        assert_eq!(rows, [("app_name", 0), ("bye", 0), ("extra", 0), ("hello", 0), ("hello", 1), ("lib", 1)]);
        let lib_row = &table.rows[5];
        assert_eq!(lib_row.values, vec![None, None, Some("Bibliothek".to_owned())]);
        assert!(table.rows[3].missing(2));
    }

    #[test]
    fn edits_the_files() {
        let files = project();
        let fr = Locale::new("fr", None);
        set_value(&files, "bye", Some(&fr), "Au revoir").unwrap();
        assert!(files.text("values-fr", "strings.xml").contains("<string name=\"bye\">Au revoir</string>"));
        // Cleared: removed.
        set_value(&files, "hello", Some(&fr), "").unwrap();
        assert!(!files.text("values-fr", "strings.xml").contains("hello"));
        // A locale without a folder yet gets one.
        set_value(&files, "hello", Some(&Locale::new("de", None)), "Hallo").unwrap();
        assert_eq!(files.text("values-de", "strings.xml"), file("<string name=\"hello\">Hallo</string>"));
        set_value(&files, "hello", None, "Hi there").unwrap();
        assert!(files.text("values", "strings.xml").contains("<string name=\"hello\">Hi there</string>"));
        assert_eq!(add_key(&files, "hello", "x"), Err("Key 'hello' already exists".into()));
        add_key(&files, "welcome", "Welcome").unwrap();
        assert!(load(&files).rows.iter().any(|r| r.key == "welcome" && r.default.as_deref() == Some("Welcome")));
        set_translatable(&files, "app_name", true).unwrap();
        assert!(load(&files).rows[0].translatable);
        remove_keys(&files, &["hello".into()]).unwrap();
        assert!(!files.text("values-zh-rCN", "strings.xml").contains("hello") && !files.text("values", "strings.xml").contains("hello"));
    }

    #[test]
    fn finds_declarations() {
        let files = project();
        let fr = Locale::new("fr", None);
        let (folder, file, line, col) = declaration(&files, "hello", Some(&fr)).unwrap();
        let text = files.text(&folder, &file);
        assert_eq!(text.lines().nth(line as usize).map(|l| &l[col as usize..]).unwrap_or_default().split('>').next(), Some("<string name=\"hello\""));
        assert_eq!(declaration(&files, "hello", None).map(|d| d.0), Some("values".into()));
        // A translation that isn't there.
        assert_eq!(declaration(&files, "bye", Some(&fr)), None);
    }

    #[test]
    fn adds_a_locale_with_app_name() {
        let files = project();
        add_locale(&files, &Locale::new("es", Some("419"))).unwrap();
        // app_name is untranslatable here: the first translatable key.
        assert_eq!(files.text("values-es-r419", "strings.xml"), file("<string name=\"bye\">Bye</string>"));
        set_translatable(&files, "app_name", true).unwrap();
        add_locale(&files, &Locale::new("de", None)).unwrap();
        assert_eq!(files.text("values-de", "strings.xml"), file("<string name=\"app_name\">Calc</string>"));
        assert_eq!(load(&files).locales.len(), 4);
    }

    #[test]
    fn extracts_a_string_resource() {
        let files = Fake::default();
        files.write("values", "strings.xml", &tr::new_values_file("<string name=\"hello\">Hello</string>")).unwrap();
        assert_eq!(unique_name(&files, "hello"), "hello_2");
        assert_eq!(check_resource_name(&files, "hello"), Err("hello already exists".into()));
        assert_eq!(check_resource_name(&files, "a b"), Err("' ' is not a valid resource name character".into()));
        assert_eq!(check_resource_name(&files, ""), Err("Enter a new name".into()));
        extract_string(&files, &["values".into(), "values-fr".into()], "strings.xml", "tom", "Tom & Jerry's").unwrap();
        assert_eq!(files.read("values", "strings.xml").unwrap(), tr::new_values_file("<string name=\"hello\">Hello</string>\n    <string name=\"tom\">Tom &amp; Jerry\\'s</string>"));
        assert_eq!(files.read("values-fr", "strings.xml").unwrap(), tr::new_values_file("<string name=\"tom\">Tom &amp; Jerry\\'s</string>"));
    }
}
