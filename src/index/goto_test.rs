//! Navigate › Test (Ctrl+Shift+T, ⇧⌘T on macOS), as IntelliJ's
//! GotoTestOrCodeHandler with its JavaTestFinder: from a class, the test
//! classes whose names contain its name (`NiaAppState` →
//! `NiaAppStateTest`), closest names first; from a test, the classes its
//! name is made of (`NiaAppStateTest` → `NiaAppState`, then `AppState`,
//! `State`, …), longest first. Tests are told by where they live (src/test,
//! androidTest, …) or their name, as Find in Files' test scope.

use super::lang::Lang;
use super::nav::Target;
use super::store::ProjectIndex;
use super::symbols::{Symbol, SymbolKind};

/// A test source: Find in Files' test scope, or an Android source set of
/// tests (`src/testDemo`, `src/androidTestProd`, `src/jvmTest`).
pub fn is_test_path(path: &str) -> bool {
    super::text_search::is_test_path(path) || path.split("src/").nth(1).and_then(|rest| rest.split('/').next()).is_some_and(|set| set.starts_with("test") || set.starts_with("androidTest") || set.ends_with("Test"))
}

/// What the action starts from, and where it leads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    /// The class's name ("NiaAppState").
    pub name: String,
    /// Whether that class is a test: then `targets` are its subjects.
    pub is_test: bool,
    pub targets: Vec<Target>,
}

fn is_class(kind: SymbolKind) -> bool {
    matches!(kind, SymbolKind::Class | SymbolKind::Struct | SymbolKind::Interface | SymbolKind::Enum | SymbolKind::Protocol | SymbolKind::Trait)
}

/// The class Go to Test is for: the outermost one around the caret's line,
/// else the file's first, else the file's name (a Kotlin file of
/// top-level functions).
pub fn source_class(path: &str, symbols: &[Symbol], line: u32) -> String {
    let top = |s: &&Symbol| is_class(s.kind) && s.container.is_none();
    symbols
        .iter()
        .filter(top)
        .find(|s| s.line <= line && line <= s.end_line.max(s.line))
        .or_else(|| symbols.iter().find(top))
        .map(|s| s.name.clone())
        .unwrap_or_else(|| {
            let name = path.rsplit('/').next().unwrap_or(path);
            name.split('.').next().unwrap_or(name).to_owned()
        })
}

fn target(path: &str, s: &Symbol, lang: Lang) -> Target {
    Target { path: path.to_owned(), line: s.line, col: s.col, name: s.name.clone(), label: format!("{} · {}", s.kind.label(), lang.name()), container: s.container.clone() }
}

/// IntelliJ's NameUtilCore.splitNameIntoWordList: `NiaAppStateTest` →
/// Nia, App, State, Test; `URLParser` → URL, Parser.
fn words(name: &str) -> Vec<&str> {
    let chars: Vec<(usize, char)> = name.char_indices().collect();
    let mut out = Vec::new();
    let mut start = 0;
    for i in 1..chars.len() {
        let (at, c) = chars[i];
        let prev = chars[i - 1].1;
        let next_lower = chars.get(i + 1).is_some_and(|(_, n)| n.is_lowercase());
        let boundary = c == '_'
            || prev == '_'
            || c.is_uppercase() && (prev.is_lowercase() || prev.is_ascii_digit() || prev.is_uppercase() && next_lower)
            || c.is_ascii_digit() && !prev.is_ascii_digit();
        if boundary {
            if at > start {
                out.push(&name[start..at]);
            }
            start = at;
        }
    }
    out.push(&name[start..]);
    out.into_iter().map(|w| w.trim_matches('_')).filter(|w| !w.is_empty()).collect()
}

/// TestFinderHelper.collectPossibleClassNamesWithWeights: each run of
/// the test name's words, weighted.
fn possible_subjects(test: &str) -> Vec<(String, usize)> {
    let words = words(test);
    let n = words.len();
    let mut out = Vec::new();
    for from in 0..n {
        for to in from..n {
            out.push((words[from..=to].concat(), n - from + to));
        }
    }
    out
}

/// Go to Test from the class `name` declared in the file at `path`.
pub fn find(index: &ProjectIndex, path: &str, name: &str) -> Found {
    let is_test = is_test_path(path);
    let mut found: Vec<(usize, Target)> = Vec::new();
    if is_test {
        for (subject, weight) in possible_subjects(name) {
            for (p, entry, s) in index.symbols_named(&subject) {
                if is_class(s.kind) && s.container.is_none() && !ProjectIndex::is_external(p) && !is_test_path(p) && !found.iter().any(|(_, t)| t.path == p && t.line == s.line) {
                    // Heavier first.
                    found.push((usize::MAX - weight, target(p, s, entry.lang)));
                }
            }
        }
    } else {
        let lower = name.to_lowercase();
        for (p, entry) in &index.files {
            if ProjectIndex::is_external(p) || !is_test_path(p) {
                continue;
            }
            for s in entry.symbols.iter().filter(|s| is_class(s.kind) && s.container.is_none() && s.name != name) {
                // TestFinderHelper.calcTestNameProximity: where the name
                // starts in the test's, plus what the test's adds.
                if let Some(at) = s.name.to_lowercase().find(&lower) {
                    found.push((at + s.name.len() - name.len(), target(p, s, entry.lang)));
                }
            }
        }
    }
    found.sort_by(|a, b| (a.0, &a.1.name, &a.1.path).cmp(&(b.0, &b.1.name, &b.1.path)));
    Found { name: name.to_owned(), is_test, targets: found.into_iter().map(|(_, t)| t).collect() }
}

/// The test classes a rename of the class `name` (declared at `path`)
/// offers to rename along, as IntelliJ's `TestsRenamer`: tests (with
/// `@Test` methods) whose names contain the class's, Kotlin and Java ones;
/// none for a test itself.
pub fn tests_named_after(index: &ProjectIndex, path: &str, name: &str) -> Vec<Target> {
    let found = find(index, path, name);
    if found.is_test {
        return Vec::new();
    }
    // A test framework's class (`TestFrameworks.detectFramework`): one
    // with `@Test` methods, not a fake or a helper next to the tests.
    let has_tests = |path: &str| index.read_text(path).is_some_and(|text| text.contains("@Test"));
    found.targets.into_iter().filter(|t| t.name.contains(name) && (t.path.ends_with(".kt") || t.path.ends_with(".java")) && has_tests(&t.path)).collect()
}

/// The chooser's title: "Choose Test for NiaAppState (2 found)".
pub fn title(found: &Found) -> String {
    let what = if found.is_test { "Choose Test Subject for" } else { "Choose Test for" };
    format!("{what} {} ({} found)", found.name, found.targets.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::index::store::FileEntry;
    use crate::index::symbols;

    fn index_of(files: &[(&str, &str)]) -> ProjectIndex {
        let mut index = ProjectIndex::default();
        for (path, text) in files {
            let entry = FileEntry { lang: Lang::Kotlin, mtime: 0, size: 0, symbols: symbols::extract(Lang::Kotlin, text), bridges: Vec::new(), anonymous: Vec::new() };
            index.insert_for_test(path, entry);
        }
        index
    }

    fn names(found: &Found) -> Vec<String> {
        found.targets.iter().map(|t| t.path.clone()).collect()
    }

    #[test]
    fn splits_names_into_words() {
        assert_eq!(words("NiaAppStateTest"), ["Nia", "App", "State", "Test"]);
        assert_eq!(words("URLParser2Test"), ["URL", "Parser", "2", "Test"]);
        assert_eq!(words("my_class"), ["my", "class"]);
    }

    #[test]
    fn classes_and_their_tests() {
        let index = index_of(&[
            ("app/src/main/kotlin/AppState.kt", "class AppState {\n    class Inner\n}\n"),
            ("app/src/main/kotlin/State.kt", "class State\n"),
            ("app/src/main/kotlin/AppStateHolder.kt", "class AppStateHolder\n"),
            ("app/src/test/kotlin/AppStateTest.kt", "class AppStateTest {\n}\n"),
            ("app/src/androidTest/kotlin/AppStateScreenTest.kt", "class AppStateScreenTest\n"),
            ("app/src/test/kotlin/OtherTest.kt", "class OtherTest\n"),
            ("app/src/testDemo/kotlin/AppStateRule.kt", "class AppStateRule\n"),
        ]);
        let tests = find(&index, "app/src/main/kotlin/AppState.kt", "AppState");
        assert!(!tests.is_test);
        assert_eq!(names(&tests), ["app/src/testDemo/kotlin/AppStateRule.kt", "app/src/test/kotlin/AppStateTest.kt", "app/src/androidTest/kotlin/AppStateScreenTest.kt"]);
        assert_eq!(title(&tests), "Choose Test for AppState (3 found)");
        let subjects = find(&index, "app/src/test/kotlin/AppStateTest.kt", "AppStateTest");
        assert!(subjects.is_test);
        assert_eq!(names(&subjects), ["app/src/main/kotlin/AppState.kt", "app/src/main/kotlin/State.kt"]);
        assert_eq!(find(&index, "app/src/main/kotlin/State.kt", "Missing").targets, []);
        // The outermost class around the caret, else the file's first.
        let symbols = &index.files["app/src/main/kotlin/AppState.kt"].symbols;
        assert_eq!(source_class("app/src/main/kotlin/AppState.kt", symbols, 1), "AppState");
        assert_eq!(source_class("x/Util.kt", &[], 0), "Util");
    }
}
