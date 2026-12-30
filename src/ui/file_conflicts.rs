//! Moving or copying onto files that are already there, as IntelliJ's
//! `SkipOverwriteChoice`: a folder goes into the folder of its name file
//! by file, and each file that exists asks.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dialog::DialogFooter;
use gpui_kit::component::WindowExt as _;
use gpui_kit::{div, px, App, ParentElement as _, Styled as _, Window};

/// One file or folder to move or copy.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Transfer {
    pub source: PathBuf,
    pub dest: PathBuf,
    /// A file is at `dest` already.
    pub overwrite: bool,
}

/// Adds what moving or copying `source` to `dest` takes: itself, or, into a
/// folder of its name, what it holds (`merged` gets that source folder). A
/// file in a folder's place, or the other way round, stays where it is.
pub fn plan(source: &Path, dest: &Path, transfers: &mut Vec<Transfer>, merged: &mut Vec<PathBuf>) {
    let add = |overwrite| Transfer { source: source.to_owned(), dest: dest.to_owned(), overwrite };
    let Ok(there) = std::fs::metadata(dest) else { return transfers.push(add(false)) };
    // The same file by another name (a case-insensitive disk, a link).
    if std::fs::canonicalize(source).ok() == std::fs::canonicalize(dest).ok() {
        return;
    }
    let folder = std::fs::symlink_metadata(source).is_ok_and(|m| m.is_dir());
    if folder && there.is_dir() {
        merged.push(source.to_owned());
        let mut names: Vec<_> = std::fs::read_dir(source).into_iter().flatten().flatten().map(|e| e.file_name()).collect();
        names.sort();
        for name in names {
            plan(&source.join(&name), &dest.join(&name), transfers, merged);
        }
    } else if !folder && !source.is_dir() && there.is_file() {
        transfers.push(add(true));
    }
}

/// The first free name for a copy of `source` next to it: `Name_copy.ext`.
pub fn copy_name(source: &Path) -> PathBuf {
    let folder = source.is_dir();
    let part = |p: Option<&std::ffi::OsStr>| p.map(|s| s.to_string_lossy().into_owned());
    let (stem, extension) = if folder { (part(source.file_name()), None) } else { (part(source.file_stem()), part(source.extension())) };
    let stem = stem.unwrap_or_default();
    let mut n = 1;
    loop {
        let number = if n == 1 { String::new() } else { n.to_string() };
        let name = match &extension {
            Some(extension) => format!("{stem}_copy{number}.{extension}"),
            None => format!("{stem}_copy{number}"),
        };
        let path = source.with_file_name(name);
        if !path.exists() {
            return path;
        }
        n += 1;
    }
}

type Run = Rc<dyn Fn(Vec<Transfer>, &mut Window, &mut App)>;

/// Asks about each file that would be overwritten, then runs `run` with
/// what is to be done.
pub fn resolve(title: &'static str, transfers: Vec<Transfer>, run: impl Fn(Vec<Transfer>, &mut Window, &mut App) + 'static, window: &mut Window, cx: &mut App) {
    next(title, transfers.into(), Vec::new(), Rc::new(run), window, cx);
}

#[derive(Clone, Copy)]
enum Choice {
    Overwrite,
    Skip,
    OverwriteAll,
    SkipAll,
}

fn next(title: &'static str, mut pending: VecDeque<Transfer>, mut accepted: Vec<Transfer>, run: Run, window: &mut Window, cx: &mut App) {
    while let Some(transfer) = pending.pop_front() {
        if !transfer.overwrite {
            accepted.push(transfer);
            continue;
        }
        return ask(title, transfer, pending, accepted, run, window, cx);
    }
    run(accepted, window, cx);
}

fn ask(title: &'static str, transfer: Transfer, pending: VecDeque<Transfer>, accepted: Vec<Transfer>, run: Run, window: &mut Window, cx: &mut App) {
    let name = transfer.dest.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let folder = transfer.dest.parent().map(|p| p.display().to_string()).unwrap_or_default();
    let message = format!("File '{name}' already exists in directory '{folder}'");
    let more = pending.iter().any(|t| t.overwrite);
    let choose = Rc::new(move |choice: Choice, window: &mut Window, cx: &mut App| {
        let (transfer, mut pending, mut accepted, run) = (transfer.clone(), pending.clone(), accepted.clone(), run.clone());
        match choice {
            Choice::Overwrite => accepted.push(transfer),
            Choice::Skip => {}
            Choice::OverwriteAll => {
                accepted.push(transfer);
                accepted.extend(pending.drain(..));
            }
            Choice::SkipAll => accepted.extend(pending.drain(..).filter(|t| !t.overwrite)),
        }
        next(title, pending, accepted, run, window, cx);
    });
    window.open_dialog(cx, move |dialog, _, _| {
        let mut buttons = vec![("Overwrite", Choice::Overwrite), ("Skip", Choice::Skip)];
        if more {
            buttons.extend([("Overwrite for all", Choice::OverwriteAll), ("Skip for all", Choice::SkipAll)]);
        }
        let footer = buttons.into_iter().enumerate().fold(DialogFooter::new().gap_2(), |footer, (ix, (label, choice))| {
            let choose = choose.clone();
            let button = Button::new(("overwrite-choice", ix)).label(label).on_click(move |_, window, cx| {
                window.close_dialog(cx);
                choose(choice, window, cx);
            });
            footer.child(if ix == 0 { button.primary() } else { button.outline() })
        });
        let (enter, escape) = (choose.clone(), choose.clone());
        dialog
            .title(title)
            .w(px(520.))
            .child(div().text_sm().child(message.clone()))
            .footer(footer)
            .on_ok(move |_, window, cx| {
                let enter = enter.clone();
                window.defer(cx, move |window, cx| {
                    window.close_dialog(cx);
                    enter(Choice::Overwrite, window, cx);
                });
                false
            })
            // Closing the question skips the file.
            .on_cancel(move |_, window, cx| {
                let escape = escape.clone();
                window.defer(cx, move |window, cx| escape(Choice::Skip, window, cx));
                true
            })
    });
}

#[cfg(test)]
mod tests {
    use super::{copy_name, plan};

    #[test]
    fn folders_merge_and_existing_files_ask() {
        let dir = std::env::temp_dir().join(format!("junction-test-conflicts-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let write = |path: &str| {
            let path = dir.join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, "").unwrap();
        };
        for path in ["from/a/Same.kt", "from/a/New.kt", "from/a/sub/x", "to/a/Same.kt", "to/a/sub"] {
            write(path);
        }
        let (mut transfers, mut merged) = (Vec::new(), Vec::new());
        plan(&dir.join("from/a"), &dir.join("to/a"), &mut transfers, &mut merged);
        let found: Vec<_> = transfers.iter().map(|t| (t.source.strip_prefix(&dir).unwrap().to_owned(), t.overwrite)).collect();
        // `sub` is a file on the other side: left alone.
        assert_eq!(found, [("from/a/New.kt".into(), false), ("from/a/Same.kt".into(), true)]);
        assert_eq!(merged, [dir.join("from/a")]);
        // Onto itself: nothing.
        transfers.clear();
        plan(&dir.join("from/a/New.kt"), &dir.join("from/a/../a/New.kt"), &mut transfers, &mut merged);
        assert!(transfers.is_empty());

        assert_eq!(copy_name(&dir.join("from/a/Same.kt")), dir.join("from/a/Same_copy.kt"));
        write("from/a/Same_copy.kt");
        assert_eq!(copy_name(&dir.join("from/a/Same.kt")), dir.join("from/a/Same_copy2.kt"));
        assert_eq!(copy_name(&dir.join("from/a")), dir.join("from/a_copy"));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
