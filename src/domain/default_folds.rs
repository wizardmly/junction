//! IntelliJ's Code Folding › Fold by default: a file opens with its header
//! comment and its imports collapsed (`CodeFoldingSettings`
//! `COLLAPSE_FILE_HEADER` and `COLLAPSE_IMPORTS`, both on by default).

/// The lines where the ranges to fold start: the comment the file begins
/// with, when `header`, and the first top-level `import`, when `imports`.
/// The editor folds only ranges that start exactly there, so a line with
/// no range (a one-line comment, Java's separate imports) stays as it is.
pub fn default_fold_lines(text: &str, header: bool, imports: bool) -> Vec<usize> {
    let mut lines = Vec::new();
    if header {
        let start = text.len() - text.trim_start().len();
        if text[start..].starts_with("/*") {
            lines.push(text[..start].matches('\n').count());
        }
    }
    if imports {
        if let Some(line) = text.lines().position(|line| line.starts_with("import ")) {
            lines.push(line);
        }
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    const KOTLIN: &str = "\n/*\n * Copyright\n */\n\npackage a\n\nimport b.C\nimport d.E\n\nclass F\n";

    #[test]
    fn folds_the_header_comment_and_the_imports() {
        assert_eq!(default_fold_lines(KOTLIN, true, true), vec![1, 7]);
        assert_eq!(default_fold_lines(KOTLIN, false, true), vec![7]);
        assert_eq!(default_fold_lines(KOTLIN, true, false), vec![1]);
    }

    #[test]
    fn a_file_starting_with_code_has_no_header() {
        assert_eq!(default_fold_lines("package a\n/* not a header */\n", true, true), Vec::<usize>::new());
        // An indented `import` is not the file's import list.
        assert_eq!(default_fold_lines("fun f() {\n    import x\n}\n", true, true), Vec::<usize>::new());
    }
}
