//! Rename (Shift+F6), as Android Studio's: whether a new name is valid in
//! the language, the occurrences a rename changes (code, and optionally
//! comments and strings), applying them to a file's text, and the file a
//! class rename renames along with it.

/// An occurrence of the old name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Occurrence {
    /// Project-relative.
    pub path: String,
    /// 0-based line, and UTF-16 column (as the index reports positions).
    pub line: u32,
    pub col: u32,
    /// The line's text, for the preview.
    pub text: String,
    /// In code; not in a comment or string literal.
    pub code: bool,
    /// What the name refers to here when it's another symbol of the same
    /// name (`Other.add`, a parameter): listed, but unchecked.
    pub other: Option<String>,
}

const JAVA_KEYWORDS: &[&str] = &[
    "abstract", "assert", "boolean", "break", "byte", "case", "catch", "char", "class", "const", "continue", "default", "do", "double", "else", "enum", "extends", "final",
    "finally", "float", "for", "goto", "if", "implements", "import", "instanceof", "int", "interface", "long", "native", "new", "package", "private", "protected", "public",
    "return", "short", "static", "strictfp", "super", "switch", "synchronized", "this", "throw", "throws", "transient", "try", "void", "volatile", "while", "true", "false",
    "null",
];

/// Kotlin's hard keywords: they can't name anything without backticks.
const KOTLIN_KEYWORDS: &[&str] = &[
    "as", "break", "class", "continue", "do", "else", "false", "for", "fun", "if", "in", "interface", "is", "null", "object", "package", "return", "super", "this", "throw",
    "true", "try", "typealias", "typeof", "val", "var", "when", "while",
];

/// Whether `name` can replace an identifier in a file of this extension;
/// Android Studio's message when it can't.
pub fn check_name(extension: &str, name: &str) -> Result<(), String> {
    let invalid = || Err(format!("'{name}' is not a valid identifier"));
    let mut chars = name.chars();
    let Some(first) = chars.next() else { return invalid() };
    if !(first.is_alphabetic() || first == '_' || first == '$') || !chars.all(|c| c.is_alphanumeric() || c == '_' || c == '$') {
        return invalid();
    }
    let keywords = match extension {
        "java" => JAVA_KEYWORDS,
        "kt" | "kts" => KOTLIN_KEYWORDS,
        _ => &[],
    };
    if keywords.contains(&name) {
        return invalid();
    }
    Ok(())
}

/// Whether the word is a Kotlin keyword wherever it stands without backticks.
pub fn is_kotlin_keyword(word: &str) -> bool {
    KOTLIN_KEYWORDS.contains(&word)
}

/// A Kotlin name as code writes it: in backticks when it isn't an
/// identifier or is a keyword (`quoteIfNeeded`).
pub fn quoted(name: &str) -> String {
    if check_name("kt", name).is_ok() { name.to_owned() } else { format!("`{name}`") }
}

/// [`check_name`] of a declaration's new name: in Kotlin anything that can
/// stand in backticks (`KotlinDeclarationRenameInputValidator`).
pub fn check_new_name(extension: &str, name: &str) -> Result<(), String> {
    let quotable = matches!(extension, "kt" | "kts") && !name.trim().is_empty() && !name.contains(['`', '\n', '\r']);
    if quotable { Ok(()) } else { check_name(extension, name) }
}

/// Where a 0-based line starts. Counting the line ends of a block at a time
/// takes a tenth of finding one after another.
fn line_start(text: &str, line: u32) -> Option<usize> {
    const BLOCK: usize = 128;
    let mut left = line as usize;
    if left == 0 {
        return Some(0);
    }
    for (i, block) in text.as_bytes().chunks(BLOCK).enumerate() {
        let ends = block.iter().map(|b| u8::from(*b == b'\n')).sum::<u8>() as usize;
        if ends >= left {
            let at = block.iter().enumerate().filter(|(_, b)| **b == b'\n').nth(left - 1)?.0;
            return Some(i * BLOCK + at + 1);
        }
        left -= ends;
    }
    None
}

/// The byte offset of a 0-based line and UTF-16 column.
pub fn offset_of(text: &str, line: u32, col: u32) -> Option<usize> {
    let start = line_start(text, line)?;
    let rest = &text[start..];
    let mut units = 0u32;
    for (i, c) in rest.char_indices() {
        if units >= col || c == '\n' {
            return (units == col).then_some(start + i);
        }
        units += c.len_utf16() as u32;
    }
    (units == col).then_some(start + rest.len())
}

fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '$'
}

/// Replaces each (line, UTF-16 column, old name, new name) of a file's
/// text, against the text as it is, so one rename doesn't move another's
/// positions (a class and the variables named after it); a position where
/// its old name, as a whole word, no longer is gets skipped. The new text,
/// and how many it replaced. In Kotlin the new name is in backticks only
/// when it needs them, whatever the old one was in.
#[cfg(test)]
pub fn apply_all(text: &str, kotlin: bool, renames: &[(u32, u32, &str, &str)]) -> (String, usize) {
    let edits = renames_as_edits(text, kotlin, renames);
    (spliced(text, &edits), edits.len())
}

/// `text` with the `edits`, sorted by where they start; one reaching into
/// the one before it is left out.
pub fn spliced(text: &str, edits: &[(std::ops::Range<usize>, String)]) -> String {
    let mut out = String::with_capacity(text.len());
    let mut last = 0;
    for (range, new) in edits {
        if range.start < last {
            continue;
        }
        out.push_str(&text[last..range.start]);
        out.push_str(new);
        last = range.end;
    }
    out.push_str(&text[last..]);
    out
}

/// [`apply_all`]'s replacements, in order.
pub fn renames_as_edits(text: &str, kotlin: bool, renames: &[(u32, u32, &str, &str)]) -> Vec<(std::ops::Range<usize>, String)> {
    let mut starts: Vec<(usize, &str, &str)> = renames
        .iter()
        .filter_map(|&(line, col, old, new)| Some((offset_of(text, line, col)?, old, new)))
        .filter(|&(at, old, _)| {
            text[at..].starts_with(old)
                // A `$` before it: a Kotlin string template's reference.
                && !text[..at].chars().next_back().is_some_and(|c| c != '$' && is_word_char(c))
                && !text[at + old.len()..].chars().next().is_some_and(is_word_char)
        })
        .collect();
    starts.sort_by_key(|&(at, _, _)| at);
    starts.dedup_by_key(|&mut (at, _, _)| at);
    starts
        .iter()
        .map(|&(at, old, new)| {
            let end = at + old.len();
            let line = text[..at].rfind('\n').map_or(0, |i| i + 1);
            let prose = text[line..at].contains("//") || text[line..at].trim_start().starts_with(['*', '/']);
            let ticks = usize::from(kotlin && !prose && text[line..at].ends_with('`') && text[end..].starts_with('`'));
            (at - ticks..end + ticks, if kotlin && !prose { quoted(new).to_string() } else { new.to_owned() })
        })
        .collect()
}

/// A source folder's package: `app/src/main/java/a/b` → the source root
/// `app/src/main/java` and `a.b`. None for the root itself or other folders.
pub fn package_of(dir: &str) -> Option<(&str, String)> {
    let mut at = 0;
    while let Some(found) = dir[at..].find("src/") {
        let start = at + found;
        at = start + 4;
        if start != 0 && !dir[..start].ends_with('/') {
            continue;
        }
        let Some((set, rest)) = dir[at..].split_once('/') else { return None };
        let Some((language, package)) = rest.split_once('/') else { continue };
        if matches!(language, "java" | "kotlin") && !package.is_empty() {
            let root = &dir[..at + set.len() + 1 + language.len()];
            return Some((root, package.replace('/', ".")));
        }
    }
    None
}

/// The files that move when the package of `dir` gets the last segment
/// `new`, in every source root holding it: (from, to).
pub fn package_moves(files: &[String], dir: &str, new: &str) -> Vec<(String, String)> {
    let Some((_, package)) = package_of(dir) else { return Vec::new() };
    let old = package.replace('.', "/");
    let renamed = old.rsplit_once('/').map_or_else(|| new.to_owned(), |(parent, _)| format!("{parent}/{new}"));
    files
        .iter()
        .filter_map(|file| {
            let (folder, _) = file.rsplit_once('/')?;
            let (root, inside) = package_of(folder)?;
            let rest = file[root.len() + 1..].strip_prefix(&old)?.strip_prefix('/')?;
            (inside == package || inside.starts_with(&format!("{package}."))).then(|| (file.clone(), format!("{root}/{renamed}/{rest}")))
        })
        .collect()
}

/// The file a rename renames too: `Foo.kt` / `Foo.java` declaring `Foo`
/// becomes `Bar.kt`, and `drawable/ic.png` follows its resource.
pub fn renamed_file(path: &str, old: &str, new: &str) -> Option<String> {
    let (dir, file) = match path.rsplit_once('/') {
        Some((d, f)) => (Some(d), f),
        None => (None, path),
    };
    // A file resource is named up to the first dot (`ic.9.png`).
    let resource = crate::domain::android_resources::file_resource(path).is_some();
    let (stem, ext) = if resource { file.split_once('.')? } else { file.rsplit_once('.')? };
    if stem != old || !(resource || matches!(ext, "kt" | "java")) {
        return None;
    }
    Some(match dir {
        Some(d) => format!("{d}/{new}.{ext}"),
        None => format!("{new}.{ext}"),
    })
}

/// "3 occurrences in 2 files", as the dialog counts them.
pub fn summary(occurrences: &[&Occurrence]) -> String {
    let mut files: Vec<&str> = occurrences.iter().map(|o| o.path.as_str()).collect();
    files.sort_unstable();
    files.dedup();
    let n = occurrences.len();
    let f = files.len();
    format!("{n} occurrence{} in {f} file{}", if n == 1 { "" } else { "s" }, if f == 1 { "" } else { "s" })
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_packages_files_move_in_every_source_root() {
        assert_eq!(super::package_of("app/src/main/java/a/b"), Some(("app/src/main/java", "a.b".to_owned())));
        assert_eq!(super::package_of("src/test/kotlin/a"), Some(("src/test/kotlin", "a".to_owned())));
        assert_eq!(super::package_of("app/src/main/java"), None);
        assert_eq!(super::package_of("app/src/main/res/layout"), None);
        let files = ["app/src/main/java/a/b/X.kt", "app/src/main/java/a/b/c/Y.kt", "app/src/test/java/a/b/XTest.kt", "app/src/main/java/a/bc/Z.kt", "app/src/main/res/a/b/n.xml"].map(String::from);
        let moves = super::package_moves(&files, "app/src/main/java/a/b", "d");
        let to: Vec<&str> = moves.iter().map(|(_, to)| to.as_str()).collect();
        assert_eq!(to, ["app/src/main/java/a/d/X.kt", "app/src/main/java/a/d/c/Y.kt", "app/src/test/java/a/d/XTest.kt"]);
    }

    fn apply(text: &str, positions: &[(u32, u32)], old: &str, new: &str) -> (String, usize) {
        let renames: Vec<_> = positions.iter().map(|&(line, col)| (line, col, old, new)).collect();
        apply_all(text, true, &renames)
    }

    use super::*;

    #[test]
    fn checks_names() {
        assert_eq!(check_name("kt", "newName"), Ok(()));
        assert_eq!(check_name("java", "_x$1"), Ok(()));
        assert_eq!(check_name("kt", "fun"), Err("'fun' is not a valid identifier".into()));
        assert_eq!(check_name("java", "class"), Err("'class' is not a valid identifier".into()));
        // A Kotlin soft keyword is a fine name.
        assert_eq!(check_name("kt", "data"), Ok(()));
        assert!(check_name("kt", "1abc").is_err());
        assert!(check_name("kt", "a-b").is_err());
        assert!(check_name("kt", "").is_err());
    }

    #[test]
    fn finds_offsets_by_line_and_column() {
        let text: String = (0..400).map(|i| format!("{}é𝄞x\n", "-".repeat(i % 7))).collect();
        let mut start = 0;
        for (line, row) in text.split('\n').enumerate() {
            let line = line as u32;
            assert_eq!(offset_of(&text, line, 0), Some(start), "{line}");
            if !row.is_empty() {
                // After the é, and the two units after that.
                let dashes = line % 7;
                assert_eq!(offset_of(&text, line, dashes + 1), Some(start + dashes as usize + 2));
                assert_eq!(offset_of(&text, line, dashes + 3), Some(start + dashes as usize + 6));
            }
            start += row.len() + 1;
        }
        assert_eq!(offset_of(&text, 401, 0), None);
        assert_eq!(offset_of("", 0, 0), Some(0));
    }

    #[test]
    fn applies_occurrences() {
        let text = "val total = 1\nprint(total + totals)\n// é total\n";
        // Line 1 col 6 is `total`; col 14 is `totals` (not whole word); line 2 after an é.
        let (out, n) = apply(text, &[(0, 4), (1, 6), (1, 14), (2, 5)], "total", "sum");
        assert_eq!(n, 3);
        assert_eq!(out, "val sum = 1\nprint(sum + totals)\n// é sum\n");
        // A stale position (the text moved) is skipped.
        assert_eq!(apply("x total", &[(0, 0)], "total", "sum"), ("x total".to_string(), 0));
        assert_eq!(apply("a", &[(5, 0)], "a", "b").1, 0);
        assert_eq!(apply("\"$total\"", &[(0, 2)], "total", "sum").0, "\"$sum\"");
    }

    #[test]
    fn backticks_only_where_a_name_needs_them() {
        let text = "fun `loads a user`() {}\n// `loads a user`\nval f = ::`loads a user`\n";
        let at = [(0, 5), (1, 4), (2, 11)];
        assert_eq!(apply(text, &at, "loads a user", "loadsUser").0, "fun loadsUser() {}\n// `loadsUser`\nval f = ::loadsUser\n");
        assert_eq!(apply(text, &at, "loads a user", "loads it").0, "fun `loads it`() {}\n// `loads it`\nval f = ::`loads it`\n");
        assert_eq!(apply("load()\n", &[(0, 0)], "load", "in").0, "`in`()\n");
        // Another language's string.
        assert_eq!(apply_all("x = `total`\n", false, &[(0, 5, "total", "sum")]).0, "x = `sum`\n");
        assert_eq!(check_new_name("kt", "loads it"), Ok(()));
        assert!(check_new_name("kt", "a`b").is_err() && check_new_name("kt", " ").is_err() && check_new_name("java", "loads it").is_err());
    }

    #[test]
    fn renames_class_files() {
        assert_eq!(renamed_file("app/src/main/java/a/Foo.kt", "Foo", "Bar").as_deref(), Some("app/src/main/java/a/Bar.kt"));
        assert_eq!(renamed_file("Foo.java", "Foo", "Bar").as_deref(), Some("Bar.java"));
        assert_eq!(renamed_file("a/Utils.kt", "Foo", "Bar"), None);
        assert_eq!(renamed_file("a/Foo.xml", "Foo", "Bar"), None);
    }

    #[test]
    fn counts() {
        let o = |path: &str| Occurrence { path: path.into(), line: 0, col: 0, text: String::new(), code: true, other: None };
        let (a, b, c) = (o("a"), o("a"), o("b"));
        assert_eq!(summary(&[&a, &b, &c]), "3 occurrences in 2 files");
        assert_eq!(summary(&[&a]), "1 occurrence in 1 file");
    }
}
