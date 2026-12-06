//! Quick Definition, as IntelliJ's Ctrl+Shift+I (⌘Y on macOS): the
//! source of the declaration under the caret in a popup below it, without
//! leaving the file. Enter opens it (IntelliJ's Edit Source), Esc closes.

use gpui_kit::component::{
    WindowExt as _, h_flex,
    input::{Editor, EditorState, Enter},
};
use gpui_kit::{point, px, AppContext as _, Context, FontWeight, InteractiveElement as _, ParentElement as _, Styled as _, Window, div};

use super::{FileEditor, FileEditorEvent};
use crate::index::nav::Target;
use crate::index::service::Nav;
use crate::theme::ActivePalette as _;

/// At most this many lines of a long declaration.
const MAX_LINES: u32 = 60;

/// The lines shown for a declaration from `line` to `end`: its doc comment
/// and annotations above it too, as IntelliJ shows the whole element.
pub fn snippet(text: &str, line: u32, end: u32) -> (u32, String) {
    let lines: Vec<&str> = text.lines().collect();
    let Some(last) = lines.len().checked_sub(1) else { return (0, String::new()) };
    let mut start = (line as usize).min(last);
    while start > 0 {
        let above = lines[start - 1].trim_start();
        if above.starts_with('@') || above.starts_with("/**") || above.starts_with('*') || above.starts_with("//") || above.starts_with("/*") || above.starts_with("#[") || above.starts_with("///") {
            start -= 1;
        } else {
            break;
        }
    }
    let end = (end as usize).max(line as usize).min(last).min(start + MAX_LINES as usize - 1);
    let shown = &lines[start..=end];
    // Drop the common indent, so a member doesn't hang to the right.
    let indent = shown.iter().filter(|l| !l.trim().is_empty()).map(|l| l.len() - l.trim_start().len()).min().unwrap_or(0);
    let body = shown.iter().map(|l| l.get(indent..).unwrap_or(l.trim_start())).collect::<Vec<_>>().join("\n");
    (start as u32, body)
}

impl FileEditor {
    pub(crate) fn quick_definition(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(index) = self.code_index.clone() else { return };
        let text = self.text(cx);
        let offset = self.state.read(cx).cursor();
        let task = index.read(cx).go_to(self.path.clone(), text.clone(), offset, cx);
        cx.spawn_in(window, async move |this, cx| {
            let nav = task.await;
            this.update_in(cx, |this, window, cx| {
                let target = match nav {
                    Nav::Targets(targets) => targets.into_iter().next(),
                    Nav::Declaration => crate::index::nav::word_at(&text, offset).map(|(name, range)| {
                        let (line, col) = crate::index::nav::position(&text, range.start);
                        Target { path: this.path.clone(), line, col, name, label: String::new(), container: None }
                    }),
                };
                let Some(target) = target else {
                    Self::hint("Quick Definition", "No definition found", window, cx);
                    return;
                };
                let index = index.read(cx);
                let source = if target.path == this.path {
                    Some(text.clone())
                } else {
                    index.root().map(|root| root.join(&target.path)).and_then(|p| crate::index::text_search::read_text(&p))
                };
                let Some(source) = source else {
                    Self::hint("Quick Definition", "No definition found", window, cx);
                    return;
                };
                let end = index
                    .index
                    .read()
                    .ok()
                    .and_then(|i| i.file(&target.path).and_then(|e| e.symbols.iter().find(|s| s.line == target.line && (target.name.is_empty() || s.name == target.name)).map(|s| s.end_line)))
                    .unwrap_or(target.line + 20);
                let (_, body) = snippet(&source, target.line, end);
                let at = this.state.read(cx).range_to_bounds(&(offset..offset)).map(|b| b.bottom_left() + point(px(0.), px(4.)));
                let editor = cx.entity().downgrade();
                open(target, body, at, move |target, window, cx| {
                    window.close_dialog(cx);
                    editor.update(cx, |_, cx| cx.emit(FileEditorEvent::Navigate { targets: vec![target], at: None })).ok();
                }, window, cx);
            })
            .ok();
        })
        .detach();
    }
}

fn open(target: Target, body: String, at: Option<gpui_kit::Point<gpui_kit::Pixels>>, on_edit: impl Fn(Target, &mut Window, &mut gpui_kit::App) + 'static, window: &mut Window, cx: &mut gpui_kit::App) {
    let language = super::language_for(&target.path);
    let lines = body.lines().count().clamp(1, MAX_LINES as usize);
    let state = cx.new(|cx| {
        let mut state = EditorState::new(window, cx).language(language).line_number(false).folding(false).soft_wrap(false).default_value(body);
        state.set_readonly(true, cx);
        state
    });
    let file = target.path.rsplit(['/', '\\']).next().unwrap_or(&target.path).to_owned();
    let dir = target.path.strip_suffix(&file).unwrap_or("").trim_end_matches(['/', '\\']).to_owned();
    let muted = cx.palette().text_secondary;
    let height = (lines as f32 * 20. + 16.).min(420.);
    let on_edit = std::rc::Rc::new(on_edit);
    let focus = state.clone();
    window.open_dialog(cx, move |dialog, _, _| {
        let (on_edit, target) = (on_edit.clone(), target.clone());
        let (enter_edit, enter_target) = (on_edit.clone(), target.clone());
        let dialog = dialog
            .w(px(680.))
            .title(h_flex().gap_2().child(div().text_sm().font_weight(FontWeight::BOLD).child(file.clone())).child(div().text_xs().text_color(muted).child(dir.clone())))
            .child(
                div()
                    .h(px(height))
                    // The read-only editor would take Enter as a newline; here it opens the source.
                    .capture_action(move |_: &Enter, window, cx| {
                        cx.stop_propagation();
                        enter_edit(enter_target.clone(), window, cx);
                    })
                    .child(Editor::new(&state).bordered(false).h_full()),
            )
            .on_ok(move |_, window, cx| {
                on_edit(target.clone(), window, cx);
                false
            });
        match at {
            Some(at) => dialog.position(at).dim(false),
            None => dialog,
        }
    });
    window.defer(cx, move |window, cx| focus.update(cx, |s, cx| s.focus(window, cx)));
}

#[cfg(test)]
mod tests {
    use super::snippet;

    #[test]
    fn snippet_takes_the_doc_comment_and_drops_the_indent() {
        let text = "class A {\n    /** Adds. */\n    @JvmStatic\n    fun add(a: Int) =\n        a + 1\n\n    fun other() {}\n}\n";
        assert_eq!(snippet(text, 3, 4), (1, "/** Adds. */\n@JvmStatic\nfun add(a: Int) =\n    a + 1".to_owned()));
        assert_eq!(snippet(text, 6, 6), (6, "fun other() {}".to_owned()));
        assert_eq!(snippet("", 0, 0), (0, String::new()));
    }
}
