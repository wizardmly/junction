//! Whether renaming a source file renames a class too: Android Studio's
//! Project view shows such a file as its class, and Refactor › Rename on it
//! renames the class (with its file and references).

use super::symbols::{self, SymbolKind};
use super::lang::Lang;
use crate::domain::project_files::class_declaration;

/// The offset of the name of the class the file `path` is named after:
/// Java's `Foo.java` declaring `Foo`, or a `Foo.kt` whose only top-level
/// declaration is `Foo`. None for a file that is just a file.
pub fn class_named_after_file(path: &str, text: &str) -> Option<usize> {
    let file = path.rsplit('/').next()?;
    let (stem, lang) = match file.rsplit_once('.')? {
        (stem, "java") => (stem, Lang::Java),
        (stem, "kt") => (stem, Lang::Kotlin),
        _ => return None,
    };
    let at = class_declaration(text, stem)?;
    let symbols = symbols::extract(lang, text);
    let mut top = symbols.iter().filter(|s| s.container.is_none() && !matches!(s.kind, SymbolKind::Module | SymbolKind::Namespace));
    let class = |s: &symbols::Symbol| s.name == stem && matches!(s.kind, SymbolKind::Class | SymbolKind::Interface | SymbolKind::Enum | SymbolKind::Struct);
    match lang {
        // Java requires the public class to be named after its file.
        Lang::Java => top.any(class),
        _ => top.next().is_some_and(class) && top.next().is_none(),
    }
    .then_some(at)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_files_own_class_is_renamed_with_it() {
        let java = "package a;\n\npublic class Calc {\n    int x;\n}\nclass Other {}\n";
        assert_eq!(class_named_after_file("a/Calc.java", java), java.find("Calc {"));
        let kt = "package a\n\nimport b.C\n\nclass Calc {\n    fun add() = 1\n}\n";
        assert_eq!(class_named_after_file("a/Calc.kt", kt), kt.find("Calc {"));
        assert_eq!(class_named_after_file("a/Calc.kt", "package a\n\nobject Calc\n"), Some(18));
        // More than the class, or another name: only the file is renamed.
        assert_eq!(class_named_after_file("a/Calc.kt", "package a\n\nclass Calc\n\nfun help() = 1\n"), None);
        assert_eq!(class_named_after_file("a/Calc.kt", "package a\n\nclass Sum\n"), None);
        assert_eq!(class_named_after_file("a/Calc.txt", "class Calc"), None);
    }
}
