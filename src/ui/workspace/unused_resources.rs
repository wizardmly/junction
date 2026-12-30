//! Refactor › Remove Unused Resources…: finds them, then removes all or
//! those left checked in the preview, with Undo.

use std::rc::Rc;

use gpui_kit::component::{Sizable as _, WindowExt as _, button::Button, notification::Notification};
use gpui_kit::{App, AppContext as _, Context, Window};

use super::Workspace;
use crate::domain::rename::Occurrence;

const TITLE: &str = "Remove Unused Resources";

impl Workspace {
    pub(super) fn remove_unused_resources(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(root) = self.model.read(cx).project_root().map(|r| r.to_path_buf()) else { return };
        self.save_all_editors(cx);
        let aars: Vec<std::path::PathBuf> = self.code_index.read(cx).index.read().ok().map(|i| i.external.libraries.iter().filter_map(|l| l.aar.clone()).collect()).unwrap_or_default();
        let task = cx.background_spawn(async move { find(&root, &aars) });
        cx.spawn_in(window, async move |this, cx| {
            let found = task.await;
            this.update_in(cx, |this, window, cx| this.offer_removal(found, window, cx)).ok();
        })
        .detach();
    }

    fn offer_removal(&mut self, found: Vec<Occurrence>, window: &mut Window, cx: &mut Context<Self>) {
        if found.is_empty() {
            window.push_notification(Notification::info("No unused resources found").title(TITLE), cx);
            return;
        }
        let message = if found.len() == 1 { "1 unused resource declaration found".to_owned() } else { format!("{} unused resource declarations found", found.len()) };
        let details = found.iter().map(|o| format!("{}:{}  {}", o.path, o.line + 1, o.text)).collect();
        let workspace = cx.entity().downgrade();
        let (all, this) = (found.clone(), workspace.clone());
        let refactor: Rc<dyn Fn(&mut Window, &mut App)> = Rc::new(move |window, cx| {
            this.update(cx, |this, cx| this.remove_resources(all.clone(), window, cx)).ok();
        });
        let preview: Rc<dyn Fn(&mut Window, &mut App)> = Rc::new(move |window, cx| {
            let header = format!("{TITLE} \u{2014} {}", crate::domain::rename::summary(&found.iter().collect::<Vec<_>>()));
            let this = workspace.clone();
            // The find view is being updated while it runs this.
            let run = Rc::new(move |chosen: Vec<Occurrence>, window: &mut Window, cx: &mut App| {
                let this = this.clone();
                window.defer(cx, move |window, cx| {
                    this.update(cx, |this, cx| this.remove_resources(chosen, window, cx)).ok();
                });
            });
            let occurrences = found.clone();
            workspace
                .update(cx, |this, cx| {
                    this.find.update(cx, |find, cx| find.show_refactoring(String::new(), header, occurrences, run, cx));
                    this.show_find_window(window, cx);
                })
                .ok();
        });
        crate::ui::dialogs::choose(TITLE, message, details, "Cancel", vec![("Refactor", refactor), ("Preview", preview)], window, cx);
    }

    fn remove_resources(&mut self, chosen: Vec<Occurrence>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(root) = self.model.read(cx).project_root().map(|r| r.to_path_buf()) else { return };
        self.save_all_editors(cx);
        let places: Vec<(String, u32, u32)> = chosen.into_iter().map(|o| (o.path, o.line, o.col)).collect();
        let removed = match crate::infra::remove_resources::remove(&root, &places) {
            Ok(removed) => Rc::new(removed),
            Err(message) => {
                window.push_notification(Notification::error(message).title(TITLE), cx);
                return;
            }
        };
        self.files_changed(removed.paths(), window, cx);
        let workspace = cx.entity().downgrade();
        let count = if places.len() == 1 { "1 resource declaration".to_owned() } else { format!("{} resource declarations", places.len()) };
        let notification = Notification::success(format!("Removed {count}")).title(TITLE).action(move |_, _, _| {
            let (workspace, removed, root) = (workspace.clone(), removed.clone(), root.clone());
            Button::new("notify-undo-remove-resources").label("Undo").small().outline().on_click(move |_, window, cx| {
                let result = crate::infra::remove_resources::undo(&root, &removed);
                workspace
                    .update(cx, |this, cx| match result {
                        Err(message) => window.push_notification(Notification::error(message).title(format!("Undo {TITLE}")), cx),
                        Ok(()) => {
                            this.files_changed(removed.paths(), window, cx);
                            window.push_notification(Notification::info(format!("{TITLE} undone")).title(TITLE), cx);
                        }
                    })
                    .ok();
            })
        });
        window.push_notification(notification, cx);
    }
}

/// The unused declarations of the project at `root`, as the preview lists
/// them.
fn find(root: &std::path::Path, aars: &[std::path::PathBuf]) -> Vec<Occurrence> {
    use crate::domain::android_resources::{values_folder, ResourceSource as _};
    use crate::domain::unused_resources::{names_resources, unused};
    let mut declarations = crate::infra::resource_scanner::ResFolders { root: root.to_path_buf() }.scan();
    declarations.extend(crate::infra::remove_resources::library_declarations(aars));
    let files: Vec<(String, String)> = crate::index::store::list_files(root)
        .into_iter()
        .filter(|path| names_resources(path))
        .filter_map(|path| std::fs::read_to_string(root.join(&path)).ok().map(|text| (path, text)))
        .collect();
    let found = unused(&declarations, &files, &|path| std::path::Path::new(path).is_absolute());
    found
        .into_iter()
        .map(|d| {
            let path = d.path.to_string();
            let line = values_folder(&path).and_then(|_| files.iter().find(|f| f.0 == path)).and_then(|f| f.1.lines().nth(d.line as usize));
            let text = line.map_or_else(|| path.rsplit('/').next().unwrap_or(&path).to_owned(), |l| l.trim().to_owned());
            Occurrence { path, line: d.line, col: d.col, text, code: true, other: None }
        })
        .collect()
}
