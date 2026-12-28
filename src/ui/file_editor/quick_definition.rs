//! Quick Definition, as IntelliJ's Ctrl+Shift+I (⌘Y on macOS): the
//! source of the declaration under the caret in a popup below it, without
//! leaving the file. Enter or F4 opens it (IntelliJ's Edit Source), Esc
//! closes; the ⋮ at the top right has Edit Source and Open in Find Tool
//! Window.
//! Several declarations (overloads, same-named ones) are paged through as
//! IntelliJ's `DefinitionSwitcher` does: a dropdown of their locations,
//! then Back, "1/3", Forward (← and →, round and round).

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::component::{
    Sizable as _, WindowExt as _,
    button::Button,
    h_flex,
    input::{Editor, EditorState, Enter, MoveLeft, MoveRight},
    menu::{DropdownMenu as _, PopupMenuItem},
};
use gpui_kit::{point, px, AppContext as _, Context, Entity, FontWeight, InteractiveElement as _, IntoElement as _, ParentElement as _, Styled as _, Window, div};

use super::{FileEditor, FileEditorEvent};
use crate::index::nav::Target;
use crate::index::service::Nav;
use crate::ui::find_view::FoundItem;
use crate::theme::ActivePalette as _;

/// At most this many lines of a long declaration.
const MAX_LINES: u32 = 60;
/// The popup's width.
const WIDTH: f32 = 680.;
/// At most this many declarations to page through.
const MAX_DEFINITIONS: usize = 20;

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
                let targets = match nav {
                    Nav::Targets(targets) => targets,
                    Nav::Declaration => crate::index::nav::name_at(crate::index::lang::Lang::from_path(&this.path), &text, offset)
                        .map(|(name, range)| {
                            let (line, col) = crate::index::nav::position(&text, range.start);
                            Target { path: this.path.clone(), line, col, name, label: String::new(), container: None }
                        })
                        .into_iter()
                        .collect(),
                };
                let index = index.read(cx);
                let definitions: Vec<(Target, String)> = targets
                    .into_iter()
                    .take(MAX_DEFINITIONS)
                    .filter_map(|target| {
                        let source = if target.path == this.path {
                            text.clone()
                        } else {
                            index.file_text(&target.path)?
                        };
                        let end = index
                            .index
                            .read()
                            .ok()
                            .and_then(|i| i.file(&target.path).and_then(|e| e.symbols.iter().find(|s| s.line == target.line && (target.name.is_empty() || s.name == target.name)).map(|s| s.end_line)))
                            .unwrap_or(target.line + 20);
                        let (_, body) = snippet(&source, target.line, end);
                        Some((target, body))
                    })
                    .collect();
                if definitions.is_empty() {
                    Self::hint("Quick Definition", "No definition found", window, cx);
                    return;
                }
                let at = this.state.read(cx).range_to_bounds(&(offset..offset)).map(|b| b.bottom_left() + point(px(0.), px(4.)));
                let editor = cx.entity().downgrade();
                let find_editor = editor.clone();
                // IntelliJ's "Definition of …", the Find tab's title.
                let name = crate::index::nav::name_at(crate::index::lang::Lang::from_path(&this.path), &text, offset).map(|(name, _)| name).unwrap_or_else(|| definitions[0].0.name.clone());
                let items: Vec<FoundItem> = definitions
                    .iter()
                    .map(|(target, body)| FoundItem {
                        // The declaration's line, as IntelliJ's usage view shows it.
                        title: body.lines().find(|l| !target.name.is_empty() && l.contains(target.name.as_str())).or(body.lines().next()).unwrap_or("").trim().to_owned(),
                        deprecated: false,
                        detail: format!("{}:{}", target.path, target.line + 1),
                        icon: crate::ui::common::file_icon(&target.path),
                        target: target.clone(),
                    })
                    .collect();
                let on_find = move |window: &mut Window, cx: &mut gpui_kit::App| {
                    window.close_dialog(cx);
                    let (title, items) = (format!("Definition of {name}"), items.clone());
                    find_editor.update(cx, |_, cx| cx.emit(FileEditorEvent::ShowItems { title, items })).ok();
                };
                open(definitions, at, move |target, window, cx| {
                    window.close_dialog(cx);
                    editor.update(cx, |_, cx| cx.emit(FileEditorEvent::Navigate { targets: vec![target], at: None })).ok();
                }, on_find, window, cx);
            })
            .ok();
        })
        .detach();
    }
}

/// One declaration in the popup: where it is and its read-only source.
struct Page {
    target: Target,
    file: String,
    dir: String,
    state: Entity<EditorState>,
    lines: usize,
}

fn open(
    definitions: Vec<(Target, String)>,
    at: Option<gpui_kit::Point<gpui_kit::Pixels>>,
    on_edit: impl Fn(Target, &mut Window, &mut gpui_kit::App) + 'static,
    on_find: impl Fn(&mut Window, &mut gpui_kit::App) + 'static,
    window: &mut Window,
    cx: &mut gpui_kit::App,
) {
    let pages: Rc<Vec<Page>> = Rc::new(
        definitions
            .into_iter()
            .map(|(target, body)| {
                let language = super::language_for(&target.path);
                let lines = body.lines().count().clamp(1, MAX_LINES as usize);
                let tab = super::preview_tab_size(&target.path, language, &body, cx);
                let state = cx.new(|cx| {
                    let mut state = EditorState::new(window, cx).language(language).line_number(false).folding(false).soft_wrap(false).tab_size(tab).default_value(body);
                    state.set_readonly(true, cx);
                    state
                });
                let file = target.path.rsplit(['/', '\\']).next().unwrap_or(&target.path).to_owned();
                let dir = target.path.strip_suffix(&file).unwrap_or("").trim_end_matches(['/', '\\']).to_owned();
                Page { target, file, dir, state, lines }
            })
            .collect(),
    );
    let muted = cx.palette().text_secondary;
    // The tallest page sets the height, so paging doesn't resize the popup.
    let height = (pages.iter().map(|p| p.lines).max().unwrap_or(1) as f32 * 20. + 16.).min(420.);
    let current = Rc::new(Cell::new(0usize));
    let on_edit = Rc::new(on_edit);
    let on_find: Rc<dyn Fn(&mut Window, &mut gpui_kit::App)> = Rc::new(on_find);
    let first = pages[0].state.clone();
    // Kept inside the window when the caret is near its right edge.
    let at = at.map(|at| {
        let right = window.viewport_size().width - px(WIDTH + 16.);
        point(at.x.min(right).max(px(8.)), at.y)
    });
    window.open_dialog(cx, move |dialog, _, _| {
        let page = &pages[current.get()];
        let several = pages.len() > 1;
        let title = if several {
            switcher(pages.clone(), current.clone(), muted)
        } else {
            h_flex().gap_2().child(div().text_sm().font_weight(FontWeight::BOLD).child(page.file.clone())).child(div().text_xs().text_color(muted).child(page.dir.clone())).into_any_element()
        };
        // The ⋮ stays clear of the dialog's close button.
        let title = h_flex().w_full().gap_2().child(div().flex_1().min_w_0().child(title)).child(div().mr_6().child(more(on_edit.clone(), page.target.clone(), on_find.clone())));
        let (key_edit, key_target) = (on_edit.clone(), page.target.clone());
        let (enter_edit, enter_target) = (on_edit.clone(), page.target.clone());
        let (ok_edit, ok_target) = (on_edit.clone(), page.target.clone());
        let (keys_pages, keys_current) = (pages.clone(), current.clone());
        let (back_pages, back_current) = (pages.clone(), current.clone());
        let dialog = dialog
            .w(px(WIDTH))
            .title(title)
            .child(
                div()
                    .h(px(height))
                    // F4, IntelliJ's other Edit Source key.
                    .on_key_down(move |event: &gpui_kit::KeyDownEvent, window, cx| {
                        if event.keystroke.key == "f4" && !event.keystroke.modifiers.modified() {
                            cx.stop_propagation();
                            key_edit(key_target.clone(), window, cx);
                        }
                    })
                    // The read-only editor would take Enter as a newline; here it opens the source.
                    .capture_action(move |_: &Enter, window, cx| {
                        cx.stop_propagation();
                        enter_edit(enter_target.clone(), window, cx);
                    })
                    // IntelliJ's Back and Forward (← and →) when there are several,
                    // taken before the editor moves its caret.
                    .capture_action(move |_: &MoveLeft, window, cx| {
                        if back_pages.len() > 1 {
                            cx.stop_propagation();
                            show(&back_pages, &back_current, (back_current.get() + back_pages.len() - 1) % back_pages.len(), window, cx);
                        }
                    })
                    .capture_action(move |_: &MoveRight, window, cx| {
                        if keys_pages.len() > 1 {
                            cx.stop_propagation();
                            show(&keys_pages, &keys_current, (keys_current.get() + 1) % keys_pages.len(), window, cx);
                        }
                    })
                    .child(Editor::new(&page.state).bordered(false).h_full().text_size(gpui_kit::px(crate::ui::diff_panes::font_size()))),
            )
            .on_ok(move |_, window, cx| {
                ok_edit(ok_target.clone(), window, cx);
                false
            });
        match at {
            Some(at) => dialog.position(at).dim(false),
            None => dialog,
        }
    });
    window.defer(cx, move |window, cx| first.update(cx, |s, cx| s.focus(window, cx)));
}

/// The ⋮ at the top right: IntelliJ's gear actions, Edit Source (F4,
/// Enter) and Open in Find Tool Window.
fn more(
    on_edit: Rc<impl Fn(Target, &mut Window, &mut gpui_kit::App) + 'static>,
    target: Target,
    on_find: Rc<dyn Fn(&mut Window, &mut gpui_kit::App)>,
) -> impl gpui_kit::IntoElement {
    crate::ui::common::tool_button("quick-definition-more", crate::ui::as_icons::MORE_VERTICAL, "More").dropdown_menu(move |menu, _, _| {
        let (on_edit, target, on_find) = (on_edit.clone(), target.clone(), on_find.clone());
        menu.item(PopupMenuItem::new("Edit Source").icon(crate::ui::as_icons::EDIT).on_click(move |_, window, cx| on_edit(target.clone(), window, cx)))
            .item(PopupMenuItem::new("Open in Find Tool Window").icon(crate::ui::as_icons::TW_FIND).on_click(move |_, window, cx| on_find(window, cx)))
    })
}

/// Shows page `ix` and gives its editor the focus.
fn show(pages: &[Page], current: &Cell<usize>, ix: usize, window: &mut Window, cx: &mut gpui_kit::App) {
    current.set(ix);
    pages[ix].state.update(cx, |s, cx| s.focus(window, cx));
    window.refresh();
}

/// The title with several declarations: a dropdown of their locations, then
/// Back, "2/3", Forward.
fn switcher(pages: Rc<Vec<Page>>, current: Rc<Cell<usize>>, muted: gpui_kit::Hsla) -> gpui_kit::AnyElement {
    let ix = current.get();
    let page = &pages[ix];
    let label = format!("{}:{}", page.file, page.target.line + 1);
    let step = |id: &'static str, icon: crate::ui::as_icons::AsIcon, tooltip: &'static str, by: usize| {
        let (pages, current) = (pages.clone(), current.clone());
        crate::ui::common::tool_button(id, icon, tooltip).on_click(move |_, window, cx| show(&pages, &current, (current.get() + by) % pages.len(), window, cx))
    };
    let (menu_pages, menu_current) = (pages.clone(), current.clone());
    h_flex()
        .gap_1()
        .child(
            Button::new("quick-definition-chooser")
                .small()
                .outline()
                .label(label)
                .icon(crate::ui::as_icons::CHEVRON_DOWN)
                .dropdown_menu(move |mut menu, _, _| {
                    for (i, page) in menu_pages.iter().enumerate() {
                        let (pages, current) = (menu_pages.clone(), menu_current.clone());
                        menu = menu.item(PopupMenuItem::new(format!("{}:{}  {}", page.file, page.target.line + 1, page.dir)).checked(i == menu_current.get()).on_click(move |_, window, cx| show(&pages, &current, i, window, cx)));
                    }
                    menu
                }),
        )
        .child(step("quick-definition-back", crate::ui::as_icons::PLAY_BACK, "Back (←)", pages.len() - 1))
        .child(div().text_xs().text_color(muted).child(format!("{}/{}", ix + 1, pages.len())))
        .child(step("quick-definition-forward", crate::ui::as_icons::PLAY_FORWARD, "Forward (→)", 1))
        .into_any_element()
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
