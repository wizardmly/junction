//! The status bar's caret widgets (line:column, line separator, encoding,
//! indent), redrawn on their own as the caret moves, and the notification
//! history behind the Notifications tool window.

use gpui_kit::component::{
    Icon, Sizable as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    menu::{DropdownMenu as _, PopupMenu, PopupMenuItem},
};
use crate::ui::as_icons as icons;
use gpui_kit::{
    Context, Entity, InteractiveElement as _, IntoElement, ParentElement as _, Render, SharedString, StatefulInteractiveElement as _,
    Styled as _, Subscription, Window, div, prelude::FluentBuilder as _,
};

use crate::theme::ActivePalette as _;
use crate::ui::file_editor::FileEditor;

pub struct CaretStatus {
    editor: Option<Entity<FileEditor>>,
    _subscriptions: Vec<Subscription>,
}

impl CaretStatus {
    pub fn new() -> Self {
        Self { editor: None, _subscriptions: Vec::new() }
    }

    /// Follows the active editor (None while the diff, merge or no file is in front).
    pub fn set_editor(&mut self, editor: Option<Entity<FileEditor>>, cx: &mut Context<Self>) {
        if self.editor.as_ref().map(|e| e.entity_id()) == editor.as_ref().map(|e| e.entity_id()) {
            return;
        }
        self._subscriptions.clear();
        if let Some(editor) = &editor {
            let input = editor.read(cx).input().clone();
            self._subscriptions.push(cx.observe(&input, |_, _, cx| cx.notify()));
            self._subscriptions.push(cx.observe(editor, |_, _, cx| cx.notify()));
        }
        self.editor = editor;
        cx.notify();
    }
}

impl Render for CaretStatus {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = cx.palette().clone();
        let Some(editor) = &self.editor else { return h_flex() };
        let editor_entity = editor.clone();
        let editor = editor.read(cx);
        let (line, column) = editor.caret(cx);
        let format = editor.format().clone();
        let read_only = editor.revision().is_some();
        let widget = |id: &'static str, text: SharedString, tooltip: &'static str| {
            div()
                .id(id)
                .px_1()
                .rounded_sm()
                .cursor_pointer()
                .hover(|s| s.bg(palette.hover))
                .tooltip(move |window, cx| gpui_kit::component::tooltip::Tooltip::new(tooltip).build(window, cx))
                .child(text)
        };
        h_flex()
            .gap_1()
            .child(widget("status-caret", format!("{line}:{column}").into(), "Go to Line/Column").on_click(|_, window, cx| {
                window.dispatch_action(Box::new(crate::ui::workspace::GotoLine), cx)
            }))
            .child(widget("status-separator", if format.crlf { "CRLF" } else { "LF" }.into(), "Line Separator"))
            .child(widget("status-encoding", "UTF-8".into(), "File Encoding"))
            .child(indent_widget(editor_entity, &format, palette.text_secondary))
            .when(read_only, |el| el.child(Icon::new(icons::LOCKED).xsmall().text_color(palette.text_secondary)))
    }
}

/// The indent ("4 spaces"), which opens IntelliJ's code style popup:
/// `CodeStyleStatusBarWidget` with `DetectableIndentOptionsProvider`'s
/// actions. Its tooltip says "Indent: 2 spaces  Detected".
fn indent_widget(editor: Entity<FileEditor>, format: &crate::ui::file_editor::TextFormat, color: gpui_kit::Hsla) -> impl IntoElement {
    let tooltip: SharedString = if format.indent_source.detected { format!("Indent: {}  Detected", format.indent) } else { format!("Indent: {}", format.indent) }.into();
    Button::new("status-indent")
        .ghost()
        .xsmall()
        .label(format.indent.clone())
        .text_color(color)
        .tooltip(tooltip)
        .dropdown_menu_with_anchor(gpui_kit::Anchor::BottomRight, move |menu, _, cx| {
            let (source, language) = {
                let editor = editor.read(cx);
                (editor.format().indent_source, editor.language_display_name(cx))
            };
            indent_menu(menu, editor.clone(), source, language)
        })
}

fn indent_menu(mut menu: PopupMenu, editor: Entity<FileEditor>, source: crate::ui::file_editor::IndentSource, language: String) -> PopupMenu {
    let detection = source.detected || source.rejected.is_some();
    menu = menu.label(if detection { "Indents Detection".to_owned() } else { format!("{language} Code Style") });
    if source.detected {
        let configured = source.configured.title();
        let reject = |reindent: bool| {
            let editor = editor.clone();
            move |_: &gpui_kit::ClickEvent, window: &mut Window, cx: &mut gpui_kit::App| editor.update(cx, |editor, cx| editor.reject_detected_indent(reindent, window, cx))
        };
        menu = menu
            .item(PopupMenuItem::new(format!("Indent New Lines with {configured}")).on_click(reject(false)))
            .item(PopupMenuItem::new(format!("Reindent File with {configured}")).on_click(reject(true)))
            .separator();
    } else if let Some(rejected) = source.rejected {
        let editor = editor.clone();
        menu = menu
            .item(PopupMenuItem::new(format!("Indent New Lines with {}  detected", rejected.label())).on_click(move |_, _, cx| editor.update(cx, |editor, cx| editor.restore_detected_indent(cx))))
            .separator();
    }
    menu = menu.item(PopupMenuItem::new(format!("Configure Indents for {language}…")).on_click(|_, window, cx| crate::ui::settings_dialog::open_page(None, "Code Style", window, cx)));
    if detection {
        menu = menu.item(PopupMenuItem::new("Disable Indents Detection").on_click(|_, _, cx| crate::settings::Settings::update(cx, |s| s.code_style.detect_indents = false)));
    }
    if !source.detection_on {
        menu = menu.item(PopupMenuItem::new("Enable Indents Detection").on_click(|_, _, cx| crate::settings::Settings::update(cx, |s| s.code_style.detect_indents = true)));
    }
    menu
}

/// One entry of the notification history.
#[derive(Clone)]
pub struct NotificationRecord {
    pub title: String,
    pub message: String,
    pub error: bool,
    /// Finished with some failures (a warning).
    pub warning: bool,
    pub time: chrono::DateTime<chrono::Local>,
}
