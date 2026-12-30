//! Refactor › Move of Java and Kotlin into a package that already declares
//! one of the names, which would not compile: IntelliJ's
//! `checkNameClashConflicts`.

use std::path::Path;

use super::lang::Lang;
use super::store::ProjectIndex;
use super::symbols::{self, Symbol, SymbolKind, EXTENDS};
use crate::domain::debugger::package_of;
use crate::domain::move_code::folder_package;

/// What moving the project-relative `moves` (files and folders, from → to)
/// would collide with; empty when nothing does.
pub fn clashes(index: &ProjectIndex, root: &Path, moves: &[(String, String)]) -> Vec<String> {
    // Each file that moves, with where it goes.
    let files: Vec<(&str, String)> = index
        .all_files
        .iter()
        .filter_map(|file| {
            moves.iter().find_map(|(from, to)| {
                let rest = file.strip_prefix(from.as_str()).filter(|rest| rest.is_empty() || rest.starts_with('/'))?;
                Some((file.as_str(), format!("{to}{rest}")))
            })
        })
        .collect();
    let parent = |path: &str| path.rsplit_once('/').map_or_else(String::new, |(dir, _)| dir.to_owned());
    let mut found = Vec::new();
    for (from, to) in &files {
        let Some(lang) = lang_of(from) else { continue };
        let (Some(was), Some(is)) = (folder_package(&parent(from)), folder_package(&parent(to))) else { continue };
        let Ok(text) = std::fs::read_to_string(root.join(from)) else { continue };
        // A file that doesn't declare its folder's package keeps its own.
        if was == is || package_of(&text) != was {
            continue;
        }
        for symbol in symbols::extract_shared(lang, &text).iter().filter(|s| s.container.is_none() && comparable_kind(s.kind).is_some()) {
            for (path, entry, other) in index.project_symbols_named(&symbol.name) {
                // Not what moves along, nor a file the move replaces.
                if files.iter().any(|(moved, dest)| path == *moved || path == dest) || !matches!(entry.lang, Lang::Kotlin | Lang::Java) || other.container.is_some() || comparable_kind(other.kind) != comparable_kind(symbol.kind) {
                    continue;
                }
                let Ok(other_text) = std::fs::read_to_string(root.join(path)) else { continue };
                if package_of(&other_text) != is {
                    continue;
                }
                // Functions that take something else are overloads, and a
                // private function or property is its own file's.
                if !symbol.kind.is_type() && (private(&text, symbol) || private(&other_text, other)) {
                    continue;
                }
                if is_function(symbol.kind) && !same_signature((lang, &text, symbol), (entry.lang, &other_text, other)) {
                    continue;
                }
                let scope = if is.is_empty() { "the default package".to_owned() } else { format!("package {is}") };
                found.push(format!("Following declarations would clash: to move {} and destination {} declared in scope {scope}", render(symbol), render(other)));
                break;
            }
        }
    }
    found
}

fn lang_of(path: &str) -> Option<Lang> {
    match path.rsplit('.').next() {
        Some("kt") => Some(Lang::Kotlin),
        Some("java") => Some(Lang::Java),
        _ => None,
    }
}

fn is_function(kind: SymbolKind) -> bool {
    matches!(kind, SymbolKind::Function | SymbolKind::Method)
}

/// Which declarations of a package can't share a name: 0 types, 1
/// functions, 2 properties.
fn comparable_kind(kind: SymbolKind) -> Option<u8> {
    match kind {
        _ if kind.is_type() => Some(0),
        _ if is_function(kind) => Some(1),
        SymbolKind::Property | SymbolKind::Constant | SymbolKind::Variable | SymbolKind::Field => Some(2),
        _ => None,
    }
}

fn private(text: &str, symbol: &Symbol) -> bool {
    text.lines().nth(symbol.line as usize).is_some_and(|line| line.split_whitespace().any(|word| word == "private"))
}

fn same_signature(a: (Lang, &str, &Symbol), b: (Lang, &str, &Symbol)) -> bool {
    let types = |(lang, text, s): (Lang, &str, &Symbol)| super::overloads::parameters(lang, text, s).map(|p| p.into_iter().map(|p| (p.ty, p.vararg)).collect::<Vec<_>>());
    let receiver = |s: &Symbol| s.supers.iter().find(|x| x.starts_with(EXTENDS)).cloned();
    receiver(a.2) == receiver(b.2) && types(a).zip(types(b)).is_some_and(|(a, b)| a == b)
}

fn render(symbol: &Symbol) -> String {
    let kind = if symbol.kind == SymbolKind::Method { SymbolKind::Function } else { symbol.kind };
    let call = if is_function(symbol.kind) { "()" } else { "" };
    format!("{} {}{call}", kind.label(), symbol.name)
}

#[cfg(test)]
mod tests {
    use super::clashes;

    #[test]
    fn a_name_of_the_target_package_clashes() {
        let (dir, index) = crate::index::nav::tests::project(&[
            ("app/src/main/java/a/Moved.kt", "package a\n\nclass Foo\nfun run(x: Int) {}\nfun other() {}\nprivate fun preview() {}\nval size = 1\n"),
            ("app/src/main/java/b/There.kt", "package b\n\nclass Foo\nfun run(x: Int) {}\nfun other(y: String) {}\nprivate fun preview() {}\n"),
            ("app/src/main/java/c/Free.kt", "package c\n\nclass Bar\n"),
        ]);
        let to = |package: &str| clashes(&index, &dir, &[("app/src/main/java/a/Moved.kt".to_owned(), format!("app/src/main/java/{package}/Moved.kt"))]);
        assert_eq!(
            to("b"),
            [
                "Following declarations would clash: to move class Foo and destination class Foo declared in scope package b",
                "Following declarations would clash: to move function run() and destination function run() declared in scope package b",
            ]
        );
        assert!(to("c").is_empty());
        // The folder moved into another package's folder.
        assert_eq!(clashes(&index, &dir, &[("app/src/main/java/a".to_owned(), "app/src/main/java/b".to_owned())]).len(), 2);
        // Over the file that declares them: it is gone afterwards.
        assert!(clashes(&index, &dir, &[("app/src/main/java/a/Moved.kt".to_owned(), "app/src/main/java/b/There.kt".to_owned())]).is_empty());
    }
}
