//! The lines of a project's files that write a word, as `git grep` lists
//! them: what Rename and Find Usages look through. Outside a repository
//! (Android Studio's new projects aren't under Git) or without git, the
//! files are read here.

use std::path::Path;

/// What a search prints.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Print {
    /// `path` of each file.
    Files,
    /// `path:line:text`.
    Lines,
    /// `path:line:column:text`, the column of the line's first hit, in bytes.
    Columns,
}

/// The files under `root` with a line writing one of `words`, whole words
/// only when `whole`, of those with one of `extensions` (all when empty).
pub(super) fn search(root: &Path, words: &[&str], whole: bool, print: Print, extensions: &[&str]) -> String {
    with_git(root, words, whole, print, extensions).unwrap_or_else(|| without_git(root, words, whole, print, extensions))
}

fn with_git(root: &Path, words: &[&str], whole: bool, print: Print, extensions: &[&str]) -> Option<String> {
    let mut command = crate::git::git_process();
    // Paths as they are: quoted, `中文.kt` isn't a file of the index.
    command.args(["-c", "core.quotePath=false", "grep", "-I", "-F", "--untracked", "--exclude-standard"]);
    command.args(match print {
        Print::Files => &["-l"][..],
        Print::Lines => &["-n"],
        Print::Columns => &["-n", "--column"],
    });
    if whole {
        command.arg("-w");
    }
    for word in words {
        command.args(["-e", word]);
    }
    command.arg("--").args(extensions.iter().map(|e| format!("*.{e}")));
    let output = command.current_dir(root).output().ok()?;
    // 1: no line matches.
    matches!(output.status.code(), Some(0 | 1)).then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}

fn without_git(root: &Path, words: &[&str], whole: bool, print: Print, extensions: &[&str]) -> String {
    let mut files = super::store::list_files(root);
    files.retain(|path| extensions.is_empty() || Path::new(path).extension().is_some_and(|e| extensions.iter().any(|x| e == *x)));
    files.sort_unstable();
    let mut out = String::new();
    for path in files {
        let Ok(bytes) = std::fs::read(root.join(&path)) else { continue };
        if bytes[..bytes.len().min(8000)].contains(&0) {
            continue;
        }
        let text = String::from_utf8_lossy(&bytes);
        if !words.iter().any(|w| text.contains(w)) {
            continue;
        }
        for (number, line) in text.split('\n').enumerate() {
            let Some(at) = words.iter().filter_map(|w| first(line, w, whole)).min() else { continue };
            let line = line.strip_suffix('\r').unwrap_or(line);
            match print {
                Print::Files => {
                    out += &format!("{path}\n");
                    break;
                }
                Print::Lines => out += &format!("{path}:{}:{line}\n", number + 1),
                Print::Columns => out += &format!("{path}:{}:{}:{line}\n", number + 1, at + 1),
            }
        }
    }
    out
}

/// Where `line` first writes `word`, as a word of its own when `whole`.
fn first(line: &str, word: &str, whole: bool) -> Option<usize> {
    let part = |c: char| c.is_alphanumeric() || c == '_';
    line.match_indices(word).map(|(at, _)| at).find(|&at| !whole || !line[..at].ends_with(part) && !line[at + word.len()..].starts_with(part))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_without_a_repository_is_searched_as_one_with() {
        let dir = std::env::temp_dir().join(format!("junction-word-search-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(dir.join("src")).unwrap();
        std::fs::write(dir.join("src/A.kt"), "fun add() = 1\r\nval added = add() + add()\n").unwrap();
        std::fs::write(dir.join("src/中文.kt"), "// add\n").unwrap();
        std::fs::write(dir.join("src/b.xml"), "<Add name=\"add\"/>\n").unwrap();
        let find = |print, extensions: &[&str]| search(&dir, &["add"], true, print, extensions);
        let plain = [find(Print::Columns, &["kt"]), find(Print::Files, &[]), find(Print::Lines, &["xml"])];
        assert_eq!(plain[0], "src/A.kt:1:5:fun add() = 1\nsrc/A.kt:2:13:val added = add() + add()\nsrc/中文.kt:1:4:// add\n");
        assert_eq!(plain[1], "src/A.kt\nsrc/b.xml\nsrc/中文.kt\n");
        assert_eq!(plain[2], "src/b.xml:1:<Add name=\"add\"/>\n");
        // Git lists the same, where there is a repository.
        if crate::git::git_process().args(["init", "-q"]).current_dir(&dir).status().is_ok_and(|s| s.success()) {
            std::fs::write(dir.join(".gitattributes"), "* -text\n").unwrap();
            let mut listed: Vec<String> = find(Print::Files, &[]).lines().map(str::to_owned).collect();
            listed.sort_unstable();
            assert_eq!(listed.join("\n") + "\n", plain[1]);
        }
        std::fs::remove_dir_all(&dir).ok();
    }
}
