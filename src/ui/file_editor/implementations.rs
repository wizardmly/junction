//! Go to Implementation(s), as IntelliJ's Ctrl+Alt+B (⌥⌘B on macOS): from
//! an interface, class or method (its declaration or a use), straight to
//! its one implementation, or a "Choose Implementation of …" popup under
//! the caret listing them, the gutter markers' popup. Go to Super Method
//! (Ctrl+U, ⌘U on macOS) goes the other way: from the declaration around
//! the caret to what it overrides or implements, or a type's supertypes.
//! Go to Type Declaration (Ctrl+Shift+B, ⇧⌘B) goes to the class the
//! type of the variable, property or function at the caret names. Go to
//! Test (Ctrl+Shift+T, ⇧⌘T) goes between a class and its tests.

use gpui_kit::{point, px, Context, Window};

use super::{FileEditor, FileEditorEvent};

impl FileEditor {
    pub(crate) fn goto_implementation(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(index) = self.code_index.clone() else { return };
        let text = self.text(cx);
        let offset = self.state.read(cx).cursor();
        let task = index.read(cx).implementations(self.path.clone(), text, offset, cx);
        cx.spawn_in(window, async move |this, cx| {
            let found = task.await;
            this.update_in(cx, |this, window, cx| match found {
                Some((title, targets)) if !targets.is_empty() => {
                    let at = this.state.read(cx).range_to_bounds(&(offset..offset)).map_or_else(|| window.mouse_position(), |b| b.bottom_left() + point(px(0.), px(4.)));
                    cx.emit(FileEditorEvent::ChooseTargets { title, targets, at });
                }
                Some(_) => Self::hint("Go to Implementation", "No implementations found", window, cx),
                None => Self::hint("Go to Implementation", "Cannot find declaration to go to", window, cx),
            })
            .ok();
        })
        .detach();
    }

    /// Navigate › Super Method, as IntelliJ's GotoSuperAction: one target
    /// opens, several list in a chooser under the caret; none does nothing.
    pub(crate) fn goto_super(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(index) = self.code_index.clone() else { return };
        let text = self.text(cx);
        let offset = self.state.read(cx).cursor();
        let kotlin = self.path.ends_with(".kt") || self.path.ends_with(".kts");
        let task = index.read(cx).super_targets(self.path.clone(), text, offset, cx);
        cx.spawn_in(window, async move |this, cx| {
            let Some((of, targets)) = task.await.filter(|(_, targets)| !targets.is_empty()) else { return };
            this.update_in(cx, |this, window, cx| {
                let at = this.state.read(cx).range_to_bounds(&(offset..offset)).map_or_else(|| window.mouse_position(), |b| b.bottom_left() + point(px(0.), px(4.)));
                cx.emit(FileEditorEvent::ChooseTargets { title: of.title(kotlin).to_owned(), targets, at });
            })
            .ok();
        })
        .detach();
    }

    /// Navigate › Type Declaration, as IntelliJ's GotoTypeDeclarationAction:
    /// one class opens, several list in a "Choose Type" popup; none does
    /// nothing.
    pub(crate) fn goto_type_declaration(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(index) = self.code_index.clone() else { return };
        let text = self.text(cx);
        let offset = self.state.read(cx).cursor();
        let task = index.read(cx).type_declaration(self.path.clone(), text, offset, cx);
        cx.spawn_in(window, async move |this, cx| {
            let targets = task.await;
            if targets.is_empty() {
                return;
            }
            this.update_in(cx, |this, window, cx| {
                let at = this.state.read(cx).range_to_bounds(&(offset..offset)).map_or_else(|| window.mouse_position(), |b| b.bottom_left() + point(px(0.), px(4.)));
                cx.emit(FileEditorEvent::ChooseTargets { title: "Choose Type".to_owned(), targets, at });
            })
            .ok();
        })
        .detach();
    }

    /// Navigate › Test, as IntelliJ's GotoTestOrCodeHandler: from a class,
    /// "Choose Test for …" with Create New Test… last (alone when there is
    /// no test); from a test, its subject, or a chooser of them.
    pub(crate) fn goto_test(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(index) = self.code_index.clone() else { return };
        let text = self.text(cx);
        let offset = self.state.read(cx).cursor();
        let task = index.read(cx).tests_for(self.path.clone(), text, offset, cx);
        cx.spawn_in(window, async move |this, cx| {
            let Some(found) = task.await else { return };
            this.update_in(cx, |this, window, cx| {
                let at = this.state.read(cx).range_to_bounds(&(offset..offset)).map_or_else(|| window.mouse_position(), |b| b.bottom_left() + point(px(0.), px(4.)));
                let title = crate::index::goto_test::title(&found);
                match (found.is_test, found.targets.is_empty()) {
                    (true, true) => Self::hint("Go to Test Subject", "No test subjects found", window, cx),
                    (true, false) => cx.emit(FileEditorEvent::ChooseTargets { title, targets: found.targets, at }),
                    (false, _) if this.jvm_style().is_none() && found.targets.is_empty() => Self::hint("Go to Test", "No tests found", window, cx),
                    (false, _) if this.jvm_style().is_none() => cx.emit(FileEditorEvent::ChooseTargets { title, targets: found.targets, at }),
                    (false, _) => cx.emit(FileEditorEvent::ChooseTests { title, targets: found.targets, at }),
                }
            })
            .ok();
        })
        .detach();
    }

    /// Navigate > Related Symbol: the layouts, menus and manifest entry of
    /// the class at the caret, or the classes showing this layout.
    pub(crate) fn goto_related(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(index) = self.code_index.clone() else { return };
        let text = self.text(cx);
        let offset = self.state.read(cx).cursor();
        let line = text.get(..offset).map_or(0, |before| before.matches('\n').count()) as u32;
        let task = index.read(cx).related(self.path.clone(), text, line, cx);
        cx.spawn_in(window, async move |this, cx| {
            let targets = task.await;
            this.update_in(cx, |this, window, cx| {
                if targets.is_empty() {
                    return Self::hint("Related Symbol", "No related symbols", window, cx);
                }
                let at = this.state.read(cx).range_to_bounds(&(offset..offset)).map_or_else(|| window.mouse_position(), |b| b.bottom_left() + point(px(0.), px(4.)));
                cx.emit(FileEditorEvent::ChooseTargets { title: "Go to Related Files".to_owned(), targets, at });
            })
            .ok();
        })
        .detach();
    }
}
