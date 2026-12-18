use super::*;
use crate::input::EditorMode;
use std::ops::Range;

use lsp_types::{CompletionItem, Hover};

#[derive(Clone, Debug, Default)]
pub struct CompletionMenuState {
    pub open: bool,
    pub trigger_start_offset: Option<usize>,
    pub query: String,
    pub items: Vec<CompletionItem>,
    /// Junction: Quick Documentation was asked for while the menu is open,
    /// so the selected item's documentation shows beside it until it closes
    /// (IntelliJ's `LookupPopupContext`).
    pub docs: bool,
    revision: u64,
}

impl CompletionMenuState {
    /// Bumped whenever the content changes.
    ///
    /// A renderer that mirrors this menu compares revisions to decide whether
    /// to rebuild, so it never has to compare the item list itself.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub(super) fn bump(&mut self) {
        self.revision = self.revision.wrapping_add(1);
    }
}

#[derive(Clone, Debug, Default)]
pub struct CodeActionMenuState {
    pub open: bool,
    pub items: Vec<CodeActionItem>,
    revision: u64,
}

impl CodeActionMenuState {
    /// Bumped whenever the content changes. See [`CompletionMenuState::revision`].
    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub(super) fn bump(&mut self) {
        self.revision = self.revision.wrapping_add(1);
    }
}

#[derive(Clone, Debug)]
pub struct HoverPopoverState {
    pub symbol_range: Range<usize>,
    pub hover: Hover,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct ContextMenuContent {
    pub(crate) completion: CompletionMenuState,
    pub(crate) code_action: CodeActionMenuState,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputOverlayKind {
    Completion,
    CodeAction,
}

impl InputBaseState<EditorMode> {
    pub fn present_completion_items(
        &mut self,
        trigger_start_offset: usize,
        query: impl Into<String>,
        items: Vec<CompletionItem>,
        cx: &mut Context<Self>,
    ) {
        self.extras
            .context_menu_content
            .completion
            .trigger_start_offset = Some(trigger_start_offset);
        self.extras.context_menu_content.completion.query = query.into();
        self.extras.context_menu_content.completion.items = items;
        self.extras.context_menu_content.completion.open =
            !self.extras.context_menu_content.completion.items.is_empty();
        let open = self.extras.context_menu_content.completion.open;
        self.extras.context_menu_content.completion.docs &= open;
        self.extras.context_menu_content.completion.bump();
        cx.notify();
    }

    /// Junction: Quick Documentation while the completion menu is open:
    /// the selected item's documentation shows beside the menu, following
    /// the selection, until the menu closes. False when no menu is open.
    pub fn show_completion_docs(&mut self, cx: &mut Context<Self>) -> bool {
        let menu = &mut self.extras.context_menu_content.completion;
        if !menu.open {
            return false;
        }
        if !menu.docs {
            menu.docs = true;
            menu.bump();
            cx.notify();
        }
        true
    }

    /// Junction: the text as it would read with `item` picked in place of
    /// `fallback_range`, and where the item's word starts in it: what the
    /// item's documentation is looked up on. Additional edits (an import)
    /// are left out, so the lines stay where they are.
    pub fn completion_preview(&self, item: &CompletionItem, fallback_range: Range<usize>) -> (Rope, usize) {
        let (range, new_text) = self.completion_edit(item, fallback_range);
        let new_text = new_text.replacen("$0", "", 1);
        let mut text = self.text.clone();
        text.replace(range.clone(), &new_text);
        (text, range.start)
    }

    /// The range an item replaces and the text it puts there.
    fn completion_edit(&self, item: &CompletionItem, fallback_range: Range<usize>) -> (Range<usize>, String) {
        let mut range = fallback_range;
        let mut new_text = item.label.clone();
        if let Some(edit) = item.text_edit.as_ref() {
            match edit {
                lsp_types::CompletionTextEdit::Edit(edit) => {
                    new_text.clone_from(&edit.new_text);
                    range = self.text.position_to_offset(&edit.range.start)
                        ..self.text.position_to_offset(&edit.range.end);
                }
                lsp_types::CompletionTextEdit::InsertAndReplace(edit) => {
                    new_text.clone_from(&edit.new_text);
                    range = self.text.position_to_offset(&edit.replace.start)
                        ..self.text.position_to_offset(&edit.replace.end);
                }
            }
        } else if let Some(insert_text) = item.insert_text.as_ref() {
            new_text.clone_from(insert_text);
            range = range.end..range.end;
        }
        (range, new_text)
    }

    pub fn present_code_actions(&mut self, items: Vec<CodeActionItem>, cx: &mut Context<Self>) {
        self.extras.context_menu_content.code_action.items = items;
        self.extras.context_menu_content.code_action.open = !self
            .extras
            .context_menu_content
            .code_action
            .items
            .is_empty();
        self.extras.context_menu_content.code_action.bump();
        cx.notify();
    }

    pub fn present_hover(
        &mut self,
        symbol_range: Range<usize>,
        hover: Hover,
        cx: &mut Context<Self>,
    ) {
        self.extras.hover_popover = Some(HoverPopoverState {
            symbol_range,
            hover,
        });
        cx.notify();
    }

    pub fn present_diagnostic(
        &mut self,
        diagnostic: crate::input::DiagnosticEntry,
        cx: &mut Context<Self>,
    ) {
        self.diagnostic_popover = Some(Rc::new(diagnostic));
        cx.notify();
    }

    pub fn clear_diagnostic_popover(&mut self, cx: &mut Context<Self>) {
        if self.diagnostic_popover.take().is_some() {
            cx.notify();
        }
    }

    pub fn route_overlay_action(
        &mut self,
        action: Box<dyn gpui::Action>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        self.handle_action_for_context_menu(action, window, cx)
    }

    pub fn set_overlay_action_handler(
        &mut self,
        handler: impl Fn(
            InputOverlayKind,
            Box<dyn gpui::Action>,
            &mut Window,
            &mut Context<InputBaseState<EditorMode>>,
        ) -> bool
        + 'static,
    ) {
        self.overlay_action_handler = Some(Rc::new(handler));
    }

    pub fn has_overlay_action_handler(&self) -> bool {
        self.overlay_action_handler.is_some()
    }

    pub fn dismiss_completion_overlay(&mut self, cx: &mut Context<Self>) {
        if self.extras.context_menu_content.completion.open {
            self.extras.context_menu_content.completion.open = false;
            self.extras.context_menu_content.completion.docs = false;
            cx.notify();
        }
    }

    pub fn dismiss_code_action_overlay(&mut self, cx: &mut Context<Self>) {
        if self.extras.context_menu_content.code_action.open {
            self.extras.context_menu_content.code_action.open = false;
            cx.notify();
        }
    }

    pub fn insert_completion(
        &mut self,
        item: &CompletionItem,
        fallback_range: Range<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (range, mut new_text) = self.completion_edit(item, fallback_range);
        // Junction: also apply the item's additional edits (an auto-import),
        // which all lie before the completed word, and keep the caret after it.
        let extra: Vec<(Range<usize>, String)> = item
            .additional_text_edits
            .iter()
            .flatten()
            .map(|e| (self.text.position_to_offset(&e.range.start)..self.text.position_to_offset(&e.range.end), e.new_text.clone()))
            .filter(|(r, _)| r.end <= range.start)
            .collect();
        // Junction: a snippet's `$0` marks where the caret goes (inside the
        // parentheses of a completed call).
        let caret = if item.insert_text_format == Some(lsp_types::InsertTextFormat::SNIPPET) {
            new_text.find("$0").inspect(|_| new_text = new_text.replacen("$0", "", 1))
        } else {
            None
        };
        self.completion_inserting = true;
        let end = range.start + caret.unwrap_or(new_text.len());
        let utf16 = self.range_to_utf16(&range);
        self.replace_text_in_range_silent(Some(utf16), &new_text, window, cx);
        if !extra.is_empty() || caret.is_some() {
            let mut shift = 0isize;
            for (r, text) in extra.iter().rev() {
                let utf16 = self.range_to_utf16(r);
                self.replace_text_in_range_silent(Some(utf16), text, window, cx);
                shift += text.len() as isize - r.len() as isize;
            }
            self.move_to((end as isize + shift) as usize, None, cx);
        }
        self.completion_inserting = false;
        self.focus(window, cx);
        // Junction: an item's command runs once its text is in (a live
        // template expands).
        if let Some(command) = &item.command {
            let argument = command.arguments.as_ref().and_then(|a| a.first()).and_then(|v| v.as_str()).map(str::to_owned);
            cx.emit(crate::input::InputEvent::CompletionCommand { command: command.command.clone(), argument });
        }
    }

    #[doc(hidden)]
    pub fn completion_menu_state(&self) -> &CompletionMenuState {
        &self.extras.context_menu_content.completion
    }

    #[doc(hidden)]
    pub fn code_action_menu_state(&self) -> &CodeActionMenuState {
        &self.extras.context_menu_content.code_action
    }

    pub fn hover_popover(&self) -> Option<&HoverPopoverState> {
        self.extras.hover_popover.as_ref()
    }

    pub fn dismiss_lsp_overlays(&mut self, cx: &mut Context<Self>) {
        self.hide_context_menu(cx);
        self.clear_hover_state(cx);
    }
}
