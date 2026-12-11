//! Matching brace highlighting, as IntelliJ's BraceHighlightingHandler:
//! the brace next to the caret and its pair get MATCHED_BRACE_ATTRIBUTES'
//! background, worked out off the main thread whenever the caret or the
//! text changes. Also Move Caret to Matching Brace (Ctrl+Shift+M, ⌃M on
//! macOS), IntelliJ's MatchBraceAction. The matching is
//! `index::brace_match`, and `index::xml_brace` in XML files.

use gpui_kit::component::input::{RangeDecoration, RangeDecorationCollection, RangeDecorationStyle};
use gpui_kit::{AppContext as _, Context, Hsla, KeyBinding, Task, Window, actions};

use std::ops::Range;

use super::FileEditor;
use crate::index::brace_match::Code;
use crate::index::lang::Lang;
use crate::index::xml_brace::XmlBraces;

/// Whether a file is tag markup: `Some(false)` for XML, `Some(true)`
/// for HTML (`.html` / `.htm`; XHTML is XML).
pub(super) fn markup_of(path: &str) -> Option<bool> {
    let (_, ext) = path.rsplit_once('.')?;
    if ext.eq_ignore_ascii_case("xml") || ext.eq_ignore_ascii_case("xhtml") {
        Some(false)
    } else if ext.eq_ignore_ascii_case("html") || ext.eq_ignore_ascii_case("htm") {
        Some(true)
    } else {
        None
    }
}

/// Whose braces a file has: a code language's, or XML's or HTML's tags.
#[derive(Clone, Copy)]
enum Braces {
    Code(Lang),
    Xml,
    Html,
}

impl Braces {
    fn of(path: &str) -> Option<Self> {
        match markup_of(path) {
            Some(false) => Some(Self::Xml),
            Some(true) => Some(Self::Html),
            None => Lang::from_path(path).map(Self::Code),
        }
    }

    fn highlight(self, text: &str, offset: usize) -> Option<(Range<usize>, Range<usize>)> {
        match self {
            Self::Code(lang) => Code::new(text, lang).highlight(offset).map(|(a, b)| (a..a + 1, b..b + 1)),
            Self::Xml => XmlBraces::new(text).highlight(text, offset),
            Self::Html => XmlBraces::html(text).highlight(text, offset),
        }
    }

    fn navigation_target(self, text: &str, offset: usize) -> Option<usize> {
        match self {
            Self::Code(lang) => Code::new(text, lang).navigation_target(offset),
            Self::Xml => XmlBraces::new(text).navigation_target(offset),
            Self::Html => XmlBraces::html(text).navigation_target(offset),
        }
    }
}

actions!(file_editor, [MatchBrace]);

/// Bigger files aren't scanned on every caret move.
const MAX_TEXT: usize = 2 << 20;

pub fn bindings(context: &'static str) -> [KeyBinding; 1] {
    [KeyBinding::new(if cfg!(target_os = "macos") { "ctrl-m" } else { "ctrl-shift-m" }, MatchBrace, Some(context))]
}

#[derive(Default)]
pub(super) struct BraceHighlight {
    /// The text's length and the caret the highlighting is for.
    key: (usize, usize),
    shown: Option<RangeDecorationCollection>,
    task: Option<Task<()>>,
}

impl FileEditor {
    /// The caret moved or the text changed: the braces at the caret again.
    pub(super) fn follow_braces(&mut self, cx: &mut Context<Self>) {
        let Some(braces) = Braces::of(&self.path) else { return };
        let state = self.state.read(cx);
        let key = (state.text().len(), state.cursor());
        if self.braces.key == key {
            return;
        }
        self.braces.key = key;
        if key.0 > MAX_TEXT {
            self.show_braces(key, None, cx);
            return;
        }
        let text = state.text().to_string();
        let found = cx.background_spawn(async move { braces.highlight(&text, key.1) });
        self.braces.task = Some(cx.spawn(async move |this, cx| {
            let found = found.await;
            this.update(cx, |this, cx| this.show_braces(key, found, cx)).ok();
        }));
    }

    fn show_braces(&mut self, key: (usize, usize), found: Option<(Range<usize>, Range<usize>)>, cx: &mut Context<Self>) {
        if self.braces.key != key {
            return;
        }
        let color = matched_brace(cx);
        let decorations: Vec<RangeDecoration> = found
            .into_iter()
            .flat_map(|(a, b)| [a, b])
            .map(|range| RangeDecoration::new(range).with_style(RangeDecorationStyle::Fill).with_color(color))
            .collect();
        match &self.braces.shown {
            Some(shown) => shown.set(decorations, cx),
            None if !decorations.is_empty() => self.braces.shown = Some(self.state.update(cx, |e, cx| e.create_range_decorations_collection(decorations, cx))),
            None => {}
        }
    }

    /// Navigate › Navigate in File › Move Caret to Matching Brace.
    pub(crate) fn match_brace(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        let Some(braces) = Braces::of(&self.path) else { return };
        let state = self.state.read(cx);
        let text = state.text().to_string();
        let Some(to) = braces.navigation_target(&text, state.cursor()) else { return };
        self.state.update(cx, |state, cx| state.set_selected_range(to..to, cx));
    }
}

/// The new UI's MATCHED_BRACE_ATTRIBUTES background.
fn matched_brace(cx: &gpui_kit::App) -> Hsla {
    use crate::theme::ActivePalette as _;
    gpui_kit::rgb(if cx.palette().dark { 0x43454a } else { 0x93d9d9 }).into()
}
