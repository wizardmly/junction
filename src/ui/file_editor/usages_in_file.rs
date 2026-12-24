//! Find Usages in File (Ctrl+F7), IntelliJ's `FindUsagesInFile`
//! (`FindUsagesManager.findUsagesInEditor`): the first usage of the symbol
//! at the caret in this file is selected, then F3 / Shift+F3 go to the
//! next / previous one while the find bar is closed.

use std::ops::Range;

use gpui_kit::{Context, Window, actions};

use super::FileEditor;
use crate::domain::usages_in_file::{self, From};

actions!(file_editor, [FindUsagesInFile]);

/// The last Find Usages in File: its usages while the text is the one they
/// were found in.
pub(crate) struct UsagesInFile {
    usages: Vec<Range<usize>>,
    text_hash: u64,
    name: String,
    /// "Press F3 to search from the top" was shown: the next press goes
    /// round.
    again: bool,
}

fn hash(text: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    text.hash(&mut h);
    h.finish()
}

struct UsagesHint;

impl FileEditor {
    pub(super) fn find_usages_in_file(&mut self, _: &FindUsagesInFile, window: &mut Window, cx: &mut Context<Self>) {
        use gpui_kit::component::{WindowExt as _, notification::Notification};
        self.usages_in_file = None;
        let text = self.text(cx);
        let caret = self.state.read(cx).cursor();
        let Some((name, word)) = crate::index::nav::name_at(crate::index::lang::Lang::from_path(&self.path), &text, caret) else { return };
        let Some(find) = self.find_usages_at_caret(cx) else { return };
        // The declaration isn't a usage: Go to Declaration's target here.
        let declaration = self.code_index.as_ref().map(|index| index.read(cx).go_to(self.path.clone(), text.clone(), caret, cx));
        let (path, file) = (self.path.clone(), self.path.rsplit('/').next().unwrap_or(&self.path).to_owned());
        cx.spawn_in(window, async move |this, cx| {
            let (_, found) = find.await;
            let declaration = match declaration {
                Some(nav) => match nav.await {
                    crate::index::service::Nav::Declaration => Some(word.start),
                    crate::index::service::Nav::Targets(targets) => targets
                        .iter()
                        .find(|t| t.path == path)
                        .map(|t| crate::index::call_hierarchy::offset_of(&text, t.line, t.col)),
                },
                None => None,
            };
            let usages = usages_in_file::without_declaration(found.into_iter().map(|(r, _)| r).collect(), declaration);
            this.update_in(cx, |this, window, cx| {
                if this.text(cx) != text {
                    return;
                }
                let Some(first) = usages_in_file::sibling(&usages, From::Start) else {
                    window.push_notification(Notification::info(format!("Usages of {name} not found in '{file}'")).id::<UsagesHint>(), cx);
                    return;
                };
                this.state.update(cx, |state, cx| state.set_selected_range(first, cx));
                this.usages_in_file = Some(UsagesInFile { usages, text_hash: hash(&text), name, again: false });
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// F3 / Shift+F3 after Find Usages in File: the next / previous usage;
    /// past the last, IntelliJ's "press F3 to search from the top" and the
    /// next press goes round. Whether it handled the key.
    pub(super) fn step_usages_in_file(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) -> bool {
        use gpui_kit::component::{WindowExt as _, notification::Notification};
        let Some(state) = self.usages_in_file.as_mut() else { return false };
        let text = self.state.read(cx).text().to_string();
        if hash(&text) != state.text_hash {
            // Edited since: F3 is the find bar's again.
            self.usages_in_file = None;
            return false;
        }
        let selection = self.state.read(cx).selected_range();
        let from = match (forward, state.again) {
            (true, true) => From::Start,
            (false, true) => From::End,
            (true, false) => From::AfterCaret(self.state.read(cx).cursor()),
            (false, false) => From::BeforeCaret(selection.start.min(self.state.read(cx).cursor())),
        };
        state.again = false;
        match usages_in_file::sibling(&state.usages, from) {
            Some(usage) => self.state.update(cx, |s, cx| s.set_selected_range(usage, cx)),
            None => {
                state.again = true;
                let mut message = format!("Usages of {} not found", state.name);
                let (action, from_end) = if forward { ("file_editor::FindNext", "top") } else { ("file_editor::FindPrevious", "bottom") };
                match crate::ui::keymap::first_shortcut(action, cx).flatten() {
                    Some(keys) => message.push_str(&format!(", press {keys} to search from the {from_end}")),
                    None => message.push_str(&format!(", perform {} action again to search from the {from_end}", if forward { "Find Next" } else { "Find Previous" })),
                }
                window.push_notification(Notification::info(message).id::<UsagesHint>(), cx);
            }
        }
        cx.notify();
        true
    }
}
