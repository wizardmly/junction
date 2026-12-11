//! Matching brace highlighting, as IntelliJ's BraceHighlightingHandler:
//! the brace next to the caret and its pair get MATCHED_BRACE_ATTRIBUTES'
//! background, worked out off the main thread whenever the caret or the
//! text changes. Also Move Caret to Matching Brace (Ctrl+Shift+M, ⌃M on
//! macOS), IntelliJ's MatchBraceAction, and Move Caret to Code Block
//! Start / End (Ctrl+[ / Ctrl+]). The matching is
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
            Self::Html => {
                // In a script, JavaScript's braces first (IntelliJ's
                // HtmlBraceMatcher hands embedded code to its language).
                let braces = XmlBraces::html(text);
                let script = braces.script_at(offset).and_then(|r| {
                    let (a, b) = Code::new(&text[r.clone()], Lang::JavaScript).highlight(offset - r.start)?;
                    Some((r.start + a..r.start + a + 1, r.start + b..r.start + b + 1))
                });
                script.or_else(|| braces.highlight(text, offset))
            }
        }
    }

    fn navigation_target(self, text: &str, offset: usize) -> Option<usize> {
        match self {
            Self::Code(lang) => Code::new(text, lang).navigation_target(offset),
            Self::Xml => XmlBraces::new(text).navigation_target(offset),
            Self::Html => {
                let braces = XmlBraces::html(text);
                let script = braces
                    .script_at(offset)
                    .and_then(|r| Some(r.start + Code::new(&text[r.clone()], Lang::JavaScript).navigation_target(offset - r.start)?));
                script.or_else(|| braces.navigation_target(offset))
            }
        }
    }
}

actions!(file_editor, [MatchBrace, CodeBlockStart, CodeBlockEnd, CodeBlockStartWithSelection, CodeBlockEndWithSelection]);

/// Bigger files aren't scanned on every caret move.
const MAX_TEXT: usize = 2 << 20;

pub fn bindings(context: &'static str) -> [KeyBinding; 5] {
    let mac = cfg!(target_os = "macos");
    [
        KeyBinding::new(if mac { "ctrl-m" } else { "ctrl-shift-m" }, MatchBrace, Some(context)),
        KeyBinding::new(if mac { "cmd-alt-[" } else { "ctrl-[" }, CodeBlockStart, Some(context)),
        KeyBinding::new(if mac { "cmd-alt-]" } else { "ctrl-]" }, CodeBlockEnd, Some(context)),
        KeyBinding::new(if mac { "cmd-alt-shift-[" } else { "ctrl-shift-[" }, CodeBlockStartWithSelection, Some(context)),
        KeyBinding::new(if mac { "cmd-alt-shift-]" } else { "ctrl-shift-]" }, CodeBlockEndWithSelection, Some(context)),
    ]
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

impl FileEditor {
    /// Move Caret to Code Block Start / End (Ctrl+[ / Ctrl+], ⌥⌘[ / ⌥⌘] on
    /// macOS; IntelliJ's `CodeBlockStartAction` / `CodeBlockEndAction`),
    /// with Shift extending the selection from its anchor. In code files;
    /// the active caret only, as IntelliJ.
    pub(crate) fn code_block(&mut self, end: bool, select: bool, cx: &mut Context<Self>) {
        let Some(Braces::Code(lang)) = Braces::of(&self.path) else { return };
        let state = self.state.read(cx);
        let text = state.text().to_string();
        let (range, caret) = (state.selected_range(), state.cursor());
        let code = Code::new(&text, lang);
        let Some(to) = (if end { code.block_end(caret) } else { code.block_start(caret) }) else { return };
        let anchor = if !select {
            to
        } else if caret == range.start {
            range.end
        } else {
            range.start
        };
        self.state.update(cx, |state, cx| state.select_between(anchor, to, cx));
    }
}

/// The new UI's MATCHED_BRACE_ATTRIBUTES background.
fn matched_brace(cx: &gpui_kit::App) -> Hsla {
    use crate::theme::ActivePalette as _;
    gpui_kit::rgb(if cx.palette().dark { 0x43454a } else { 0x93d9d9 }).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `|` marks the caret; the highlighted braces in `«`…`»`.
    fn highlighted(path: &str, text: &str) -> String {
        let caret = text.find('|').unwrap();
        let text = text.replacen('|', "", 1);
        let Some((a, b)) = Braces::of(path).unwrap().highlight(&text, caret) else { return text };
        let (a, b) = if a.start < b.start { (a, b) } else { (b, a) };
        format!("{}«{}»{}«{}»{}", &text[..a.start], &text[a.clone()], &text[a.end..b.start], &text[b.clone()], &text[b.end..])
    }

    #[test]
    fn html_scripts_match_javascript_braces() {
        let page = "<div><script>if (a) { f('}'); }|</script></div>";
        assert_eq!(highlighted("a.html", page), "<div><script>if (a) «{» f('}'); «}»</script></div>");
        // Past the script's braces, its tags.
        assert_eq!(highlighted("a.html", "|<div><script>{</script></div>"), "«<»div><script>{</script></div«>»");
        assert_eq!(highlighted("a.html", "<div><script>x|</script></div>"), "<div><script>x</script></div>");
        // Move Caret to Matching Brace: the enclosing `{` in the script.
        let text = "<script>f({ a: [1| ] })</script>";
        let caret = text.find('|').unwrap();
        let text = text.replacen('|', "", 1);
        assert_eq!(Braces::Html.navigation_target(&text, caret), text.find('['));
        // A style's text isn't JavaScript.
        assert_eq!(highlighted("a.html", "<style>a { b: c }|</style>"), "<style>a { b: c }</style>");
        // XML has no scripts.
        assert_eq!(highlighted("a.xml", "<script>{ }|</script>"), "<script>{ }</script>");
    }
}
