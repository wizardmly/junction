//! Version Control › Confirmation › "When files are created": IntelliJ's
//! "Add File to Git" question for a file the IDE just made
//! (`VcsVFSListener` with `GitVFSListener`'s texts).

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::{v_flex, WindowExt as _};
use gpui_kit::*;

use crate::git::Repository;
use crate::model::RepoModel;
use crate::settings::{AddNewFiles, Settings};
use crate::ui::dialogs;

/// Files of each repository, as its own paths.
type Files = Vec<(Repository, Vec<String>)>;

/// The new files and folders at the project-relative `paths`: added to
/// Git, asked about or left alone, as the setting says. A file outside a
/// repository, ignored or already tracked is none of Git's business.
pub fn offer(model: Entity<RepoModel>, paths: Vec<String>, window: &mut Window, cx: &mut App) {
    if Settings::get(cx).add_new_files == AddNewFiles::Never {
        return;
    }
    let groups = model.read(cx).route_all(&paths);
    if groups.is_empty() {
        return;
    }
    let look = cx.background_spawn(async move { groups.into_iter().filter_map(untracked).collect::<Files>() });
    window
        .spawn(cx, async move |cx| {
            let files = look.await;
            if !files.is_empty() {
                cx.update(|window, cx| match Settings::get(cx).add_new_files {
                    AddNewFiles::Add => add(model, files, cx),
                    AddNewFiles::Ask => ask(model, files, window, cx),
                    AddNewFiles::Never => {}
                })
                .ok();
            }
        })
        .detach();
}

/// The files under `paths` that Git doesn't know and doesn't ignore.
fn untracked((repository, paths): (Repository, Vec<String>)) -> Option<(Repository, Vec<String>)> {
    let mut args = vec!["ls-files", "-z", "--others", "--exclude-standard", "--"];
    args.extend(paths.iter().map(String::as_str));
    let listed = repository.run(&args).ok()?;
    let files: Vec<String> = listed.split('\0').filter(|f| !f.is_empty()).map(str::to_owned).collect();
    (!files.is_empty()).then_some((repository, files))
}

fn add(model: Entity<RepoModel>, files: Files, cx: &mut App) {
    model.update(cx, |m, cx| {
        m.run_in_groups("Add to VCS", files, |repository, own| {
            let mut args = vec!["add", "--"];
            args.extend(own.iter().map(String::as_str));
            repository.run(&args)?;
            Ok(String::new())
        }, cx)
    });
}

fn ask(model: Entity<RepoModel>, files: Files, window: &mut Window, cx: &mut App) {
    let shown: Vec<String> = files.iter().flat_map(|(repository, own)| own.iter().map(|f| repository.root().join(f).display().to_string())).collect();
    let one = shown.len() == 1;
    let title = if one { "Add File to Git" } else { "Add Files to Git" };
    let question = if one { "Do you want to add the following file to Git?" } else { "Do you want to add the following files to Git?" };
    let remember = Rc::new(Cell::new(false));
    window.open_dialog(cx, move |dialog, _, _| {
        let (toggle, on_add, on_cancel) = (remember.clone(), remember.clone(), remember.clone());
        let (model, files) = (model.clone(), files.clone());
        dialog
            .title(title)
            .w(px(520.))
            .child(
                v_flex()
                    .gap_3()
                    .text_sm()
                    .child(question)
                    .child(v_flex().id("add-to-git-files").max_h(px(200.)).overflow_y_scroll().children(shown.iter().map(|f| div().child(f.clone()))))
                    .child(if one { "If you choose Cancel, you can still add it later manually." } else { "If you choose Cancel, you can still add them later manually." })
                    .child(Checkbox::new("add-to-git-remember").label("Don't ask again").checked(remember.get()).on_click(move |checked: &bool, window, _| {
                        toggle.set(*checked);
                        window.refresh();
                    })),
            )
            .footer(dialogs::footer("Add"))
            .on_ok(move |_, _, cx| {
                if on_add.get() {
                    Settings::update(cx, |s| s.add_new_files = AddNewFiles::Add);
                }
                add(model.clone(), files.clone(), cx);
                true
            })
            .on_cancel(move |_, _, cx| {
                if on_cancel.get() {
                    Settings::update(cx, |s| s.add_new_files = AddNewFiles::Never);
                }
                true
            })
    });
}

#[cfg(test)]
mod tests {
    use super::untracked;
    use crate::git::test_support::TestRepo;

    #[test]
    fn only_new_unignored_files_are_asked_about() {
        let t = TestRepo::new("add-to-git");
        for (file, text) in [(".gitignore", "*.log\n"), ("src/中 文.kt", ""), ("src/b.log", "")] {
            std::fs::create_dir_all(t.dir.join("src")).unwrap();
            std::fs::write(t.dir.join(file), text).unwrap();
        }
        let new = |paths: &[&str]| untracked((t.repo.clone(), paths.iter().map(|p| (*p).to_owned()).collect())).map(|(_, files)| files);
        assert_eq!(new(&["src"]), Some(vec!["src/中 文.kt".to_owned()]));
        assert_eq!(new(&["a.txt", "src/b.log"]), None);
    }
}
