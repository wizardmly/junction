//! A text input field that allows the user to enter text.
//!
//! Based on the `Input` example from the `gpui` crate.
//! https://github.com/zed-industries/zed/blob/main/crates/gpui/examples/input.rs
use gpui::TextAlign;
use gpui::{
    Action, App, AppContext, Bounds, ClipboardItem, Context, Edges, Entity, EntityInputHandler,
    EventEmitter, FocusHandle, Focusable, InteractiveElement as _, IntoElement, KeyBinding,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement as _, Pixels, Point,
    Render, ScrollHandle, ScrollWheelEvent, SharedString, Styled as _, Subscription,
    UTF16Selection, Window, actions, div, point, prelude::FluentBuilder as _, px,
};
use ropey::{Rope, RopeSlice};
use serde::Deserialize;
use std::borrow::Cow;
use std::cell::Cell;
use std::ops::Range;
use std::rc::Rc;
use sum_tree::Bias;
use unicode_segmentation::*;

use super::{
    DiagnosticSet, DisplayMap, InputContextMenuCapabilities, InputEditorStyle,
    InputHighlighterFactory, MASK_CHAR, MaskPattern, NativeMenu, NumberStep, WrappingIndent,
    blink_cursor::BlinkCursor,
    change::Change,
    cursor::{CursorSelection, Selections},
    selection::CursorId,
    element::{
        EditorScrollbar, EditorScrollbarSnapshot, LongestLineKey, TextElement,
        clamp_horizontal_scroll_offset,
    },
    kind::InputModeKind,
    mask_pattern::normalize_number_input,
    mode::LayoutMode,
    undo_manager::{EditIntent, UndoManager},
};
use crate::actions::{SelectDown, SelectLeft, SelectRight, SelectUp};
use crate::input::blink_cursor::CURSOR_WIDTH;
use crate::input::movement::MoveDirection;
use crate::input::{
    InputExtras as _, Position, RopeExt as _, element::RIGHT_MARGIN, layout::LastLayout,
};
use crate::{AutoScroll, StepAction};

/// Vertical clearance to retain when revealing a text position.
pub(crate) enum ScrollPadding {
    Minimal,
    SurroundingLines,
}

#[derive(Action, Clone, PartialEq, Eq, Deserialize)]
#[action(namespace = input, no_json)]
pub struct Enter {
    /// Is confirm with secondary.
    pub secondary: bool,
    /// Whether the Shift modifier was held when Enter was pressed.
    pub shift: bool,
}

impl Enter {
    /// Returns true if `action` is a primary `Enter` action (`secondary: false`),
    /// regardless of whether Shift was held.
    pub fn is_primary(action: &dyn Action) -> bool {
        action.partial_eq(&Enter {
            secondary: false,
            shift: false,
        }) || action.partial_eq(&Enter {
            secondary: false,
            shift: true,
        })
    }
}

actions!(
    input,
    [
        ActivateToken,
        Backspace,
        Delete,
        DeleteToBeginningOfLine,
        DeleteToEndOfLine,
        DeleteToPreviousWordStart,
        DeleteToNextWordEnd,
        Indent,
        Outdent,
        IndentInline,
        OutdentInline,
        MoveUp,
        MoveDown,
        MoveLeft,
        MoveRight,
        MoveHome,
        MoveEnd,
        MovePageUp,
        MovePageDown,
        SelectPageUp,
        SelectPageDown,
        AddCursorAbove,
        AddCursorBelow,
        SelectAll,
        SelectToStartOfLine,
        SelectToEndOfLine,
        SelectToStart,
        SelectToEnd,
        SelectToPreviousWordStart,
        SelectToNextWordEnd,
        ShowCharacterPalette,
        Copy,
        Cut,
        Paste,
        Undo,
        Redo,
        MoveToStartOfLine,
        MoveToEndOfLine,
        MoveToStart,
        MoveToEnd,
        MoveToPreviousWord,
        MoveToNextWord,
        Escape,
        ToggleCodeActions,
        Search,
        Replace,
        GoToDefinition,
    ]
);

#[derive(Clone)]
pub enum InputEvent {
    Change,
    PressEnter { secondary: bool, shift: bool },
    Focus,
    Blur,
    /// Junction: a completion item with a command was picked (after its
    /// text went in): the command's name and its first argument, if any.
    CompletionCommand { command: String, argument: Option<String> },
    /// Junction: the user tried to change the text of a `readonly` input
    /// (typing, Enter, Backspace, Delete, Tab, paste), which was rejected.
    ReadOnlyEdit,
}

pub(super) const CONTEXT: &str = "Input";

pub(crate) fn init(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("backspace", Backspace, Some(CONTEXT)),
        KeyBinding::new("shift-backspace", Backspace, Some(CONTEXT)),
        #[cfg(target_os = "macos")]
        KeyBinding::new("ctrl-backspace", Backspace, Some(CONTEXT)),
        KeyBinding::new("delete", Delete, Some(CONTEXT)),
        KeyBinding::new("shift-delete", Delete, Some(CONTEXT)),
        #[cfg(target_os = "macos")]
        KeyBinding::new("cmd-backspace", DeleteToBeginningOfLine, Some(CONTEXT)),
        #[cfg(target_os = "macos")]
        KeyBinding::new("cmd-delete", DeleteToEndOfLine, Some(CONTEXT)),
        #[cfg(target_os = "macos")]
        KeyBinding::new("alt-backspace", DeleteToPreviousWordStart, Some(CONTEXT)),
        #[cfg(not(target_os = "macos"))]
        KeyBinding::new("ctrl-backspace", DeleteToPreviousWordStart, Some(CONTEXT)),
        #[cfg(target_os = "macos")]
        KeyBinding::new("alt-delete", DeleteToNextWordEnd, Some(CONTEXT)),
        #[cfg(not(target_os = "macos"))]
        KeyBinding::new("ctrl-delete", DeleteToNextWordEnd, Some(CONTEXT)),
        KeyBinding::new(
            "enter",
            Enter {
                secondary: false,
                shift: false,
            },
            Some(CONTEXT),
        ),
        KeyBinding::new(
            "shift-enter",
            Enter {
                secondary: false,
                shift: true,
            },
            Some(CONTEXT),
        ),
        KeyBinding::new(
            "secondary-enter",
            Enter {
                secondary: true,
                shift: false,
            },
            Some(CONTEXT),
        ),
        // Junction: Ctrl+Shift+Enter, the debugger's Add to Watches.
        KeyBinding::new(
            "secondary-shift-enter",
            Enter {
                secondary: true,
                shift: true,
            },
            Some(CONTEXT),
        ),
        KeyBinding::new("escape", Escape, Some(CONTEXT)),
        KeyBinding::new("up", MoveUp, Some(CONTEXT)),
        KeyBinding::new("down", MoveDown, Some(CONTEXT)),
        KeyBinding::new("left", MoveLeft, Some(CONTEXT)),
        KeyBinding::new("right", MoveRight, Some(CONTEXT)),
        KeyBinding::new("pageup", MovePageUp, Some(CONTEXT)),
        KeyBinding::new("pagedown", MovePageDown, Some(CONTEXT)),
        KeyBinding::new("shift-pageup", SelectPageUp, Some(CONTEXT)),
        KeyBinding::new("shift-pagedown", SelectPageDown, Some(CONTEXT)),
        KeyBinding::new("tab", IndentInline, Some(CONTEXT)),
        KeyBinding::new("shift-tab", OutdentInline, Some(CONTEXT)),
        // Junction: no Indent / Outdent on Ctrl+] / Ctrl+[ (Cmd on macOS):
        // IntelliJ has Move Caret to Code Block End / Start there, and Back /
        // Forward on macOS's Cmd+[ / Cmd+].
        KeyBinding::new("shift-left", SelectLeft, Some(CONTEXT)),
        KeyBinding::new("shift-right", SelectRight, Some(CONTEXT)),
        KeyBinding::new("shift-up", SelectUp, Some(CONTEXT)),
        KeyBinding::new("shift-down", SelectDown, Some(CONTEXT)),
        #[cfg(not(any(target_os = "macos", target_os = "linux")))]
        KeyBinding::new("shift-alt-left", SelectLeft, Some(CONTEXT)),
        #[cfg(not(any(target_os = "macos", target_os = "linux")))]
        KeyBinding::new("shift-alt-right", SelectRight, Some(CONTEXT)),
        // Avoid Ctrl+Alt+arrows on Linux, where desktops may reserve them.
        #[cfg(target_os = "macos")]
        KeyBinding::new("cmd-alt-up", AddCursorAbove, Some(CONTEXT)),
        #[cfg(target_os = "macos")]
        KeyBinding::new("cmd-alt-down", AddCursorBelow, Some(CONTEXT)),
        #[cfg(target_os = "windows")]
        KeyBinding::new("ctrl-alt-up", AddCursorAbove, Some(CONTEXT)),
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        KeyBinding::new("shift-alt-up", AddCursorAbove, Some(CONTEXT)),
        #[cfg(target_os = "windows")]
        KeyBinding::new("ctrl-alt-down", AddCursorBelow, Some(CONTEXT)),
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        KeyBinding::new("shift-alt-down", AddCursorBelow, Some(CONTEXT)),
        KeyBinding::new("home", MoveHome, Some(CONTEXT)),
        KeyBinding::new("end", MoveEnd, Some(CONTEXT)),
        #[cfg(not(target_os = "macos"))]
        KeyBinding::new("ctrl-home", MoveToStart, Some(CONTEXT)),
        #[cfg(not(target_os = "macos"))]
        KeyBinding::new("ctrl-end", MoveToEnd, Some(CONTEXT)),
        #[cfg(not(target_os = "macos"))]
        KeyBinding::new("ctrl-shift-home", SelectToStart, Some(CONTEXT)),
        #[cfg(not(target_os = "macos"))]
        KeyBinding::new("ctrl-shift-end", SelectToEnd, Some(CONTEXT)),
        KeyBinding::new("shift-home", SelectToStartOfLine, Some(CONTEXT)),
        KeyBinding::new("shift-end", SelectToEndOfLine, Some(CONTEXT)),
        #[cfg(target_os = "macos")]
        KeyBinding::new("ctrl-shift-a", SelectToStartOfLine, Some(CONTEXT)),
        #[cfg(target_os = "macos")]
        KeyBinding::new("ctrl-shift-e", SelectToEndOfLine, Some(CONTEXT)),
        #[cfg(target_os = "macos")]
        KeyBinding::new("shift-cmd-left", SelectToStartOfLine, Some(CONTEXT)),
        #[cfg(target_os = "macos")]
        KeyBinding::new("shift-cmd-right", SelectToEndOfLine, Some(CONTEXT)),
        #[cfg(any(target_os = "macos", target_os = "linux"))]
        KeyBinding::new("alt-shift-left", SelectToPreviousWordStart, Some(CONTEXT)),
        #[cfg(not(target_os = "macos"))]
        KeyBinding::new("ctrl-shift-left", SelectToPreviousWordStart, Some(CONTEXT)),
        #[cfg(any(target_os = "macos", target_os = "linux"))]
        KeyBinding::new("alt-shift-right", SelectToNextWordEnd, Some(CONTEXT)),
        #[cfg(not(target_os = "macos"))]
        KeyBinding::new("ctrl-shift-right", SelectToNextWordEnd, Some(CONTEXT)),
        #[cfg(target_os = "macos")]
        KeyBinding::new("ctrl-cmd-space", ShowCharacterPalette, Some(CONTEXT)),
        #[cfg(target_os = "macos")]
        KeyBinding::new("cmd-a", SelectAll, Some(CONTEXT)),
        #[cfg(not(target_os = "macos"))]
        KeyBinding::new("ctrl-a", SelectAll, Some(CONTEXT)),
        #[cfg(target_os = "macos")]
        KeyBinding::new("cmd-c", Copy, Some(CONTEXT)),
        #[cfg(not(target_os = "macos"))]
        KeyBinding::new("ctrl-c", Copy, Some(CONTEXT)),
        #[cfg(target_os = "macos")]
        KeyBinding::new("cmd-x", Cut, Some(CONTEXT)),
        #[cfg(not(target_os = "macos"))]
        KeyBinding::new("ctrl-x", Cut, Some(CONTEXT)),
        #[cfg(target_os = "macos")]
        KeyBinding::new("cmd-v", Paste, Some(CONTEXT)),
        #[cfg(not(target_os = "macos"))]
        KeyBinding::new("ctrl-v", Paste, Some(CONTEXT)),
        #[cfg(target_os = "macos")]
        KeyBinding::new("ctrl-a", MoveHome, Some(CONTEXT)),
        #[cfg(target_os = "macos")]
        KeyBinding::new("cmd-left", MoveHome, Some(CONTEXT)),
        #[cfg(target_os = "macos")]
        KeyBinding::new("ctrl-e", MoveEnd, Some(CONTEXT)),
        #[cfg(target_os = "macos")]
        KeyBinding::new("cmd-right", MoveEnd, Some(CONTEXT)),
        #[cfg(target_os = "macos")]
        KeyBinding::new("cmd-z", Undo, Some(CONTEXT)),
        #[cfg(target_os = "macos")]
        KeyBinding::new("cmd-shift-z", Redo, Some(CONTEXT)),
        #[cfg(target_os = "macos")]
        KeyBinding::new("cmd-up", MoveToStart, Some(CONTEXT)),
        #[cfg(target_os = "macos")]
        KeyBinding::new("cmd-down", MoveToEnd, Some(CONTEXT)),
        #[cfg(target_os = "macos")]
        KeyBinding::new("alt-left", MoveToPreviousWord, Some(CONTEXT)),
        #[cfg(target_os = "macos")]
        KeyBinding::new("alt-right", MoveToNextWord, Some(CONTEXT)),
        #[cfg(not(target_os = "macos"))]
        KeyBinding::new("ctrl-left", MoveToPreviousWord, Some(CONTEXT)),
        #[cfg(not(target_os = "macos"))]
        KeyBinding::new("ctrl-right", MoveToNextWord, Some(CONTEXT)),
        #[cfg(target_os = "macos")]
        KeyBinding::new("cmd-shift-up", SelectToStart, Some(CONTEXT)),
        #[cfg(target_os = "macos")]
        KeyBinding::new("cmd-shift-down", SelectToEnd, Some(CONTEXT)),
        #[cfg(not(target_os = "macos"))]
        KeyBinding::new("ctrl-z", Undo, Some(CONTEXT)),
        #[cfg(not(target_os = "macos"))]
        KeyBinding::new("ctrl-y", Redo, Some(CONTEXT)),
        #[cfg(target_os = "macos")]
        KeyBinding::new("cmd-.", ToggleCodeActions, Some(CONTEXT)),
        #[cfg(not(target_os = "macos"))]
        KeyBinding::new("ctrl-.", ToggleCodeActions, Some(CONTEXT)),
        #[cfg(target_os = "macos")]
        KeyBinding::new("cmd-f", Search, Some(CONTEXT)),
        #[cfg(not(target_os = "macos"))]
        KeyBinding::new("ctrl-f", Search, Some(CONTEXT)),
        #[cfg(target_os = "macos")]
        KeyBinding::new("cmd-shift-f", Replace, Some(CONTEXT)),
        #[cfg(not(target_os = "macos"))]
        KeyBinding::new("ctrl-h", Replace, Some(CONTEXT)),
    ]);
}

/// Junction: what one typed character becomes, decided by the app (as
/// IntelliJ's `TypedHandlerDelegate`): `text` goes in place of the typed
/// character, of the `before` bytes before the caret and of the `replaces`
/// bytes after it, and the caret ends `caret` bytes into it. One edit, so
/// one Undo takes it back.
/// Junction: Smart Keys' "Unindent on Backspace" (IntelliJ's
/// `SmartBackspaceMode`): Backspace in a line's indent goes back to the
/// previous indent stop, or to where the line belongs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SmartBackspace {
    /// Disabled: one character, as anywhere.
    Off,
    /// To nearest indent position.
    Indent,
    /// To proper indent position (IntelliJ's default).
    #[default]
    AutoIndent,
}

/// Junction: how a scroll to the caret decided at the next layout moves
/// the view (IntelliJ's `ScrollType`), see `scroll_caret_on_layout`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaretScroll {
    /// Only when the caret is out of view, or within the scroll offset of
    /// an edge (`MAKE_VISIBLE`).
    MakeVisible,
    /// Also when the caret is above the third of the view, as after a move
    /// up (`CENTER_UP`, Previous Highlighted Error).
    CenterUp,
    /// Also when the caret is below the third of the view, as after a move
    /// down (`CENTER_DOWN`, Next Highlighted Error).
    CenterDown,
    /// Always (`CENTER`, navigation).
    Center,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TypedEdit {
    pub before: usize,
    pub text: String,
    pub replaces: usize,
    pub caret: usize,
}

/// Junction: asked with the text, the caret and the character typed there.
pub type TypedHook = Rc<dyn Fn(&Rope, usize, &str) -> Option<TypedEdit>>;

/// Junction: names edited together, as IntelliJ's XmlTagNameSynchronizer
/// keeps a start tag's name and its end tag's the same while either is
/// typed in.
#[derive(Clone)]
pub struct LinkedNames {
    /// The name around the caret and the one linked to it, when both read
    /// the same.
    pub find: Rc<dyn Fn(&Rope, usize) -> Option<(Range<usize>, Range<usize>)>>,
    /// What a name may hold: typing anything else ends the link.
    pub is_name_char: fn(char) -> bool,
}

/// Junction: the edits [`LinkedNames`] make: every edit to apply, where
/// each caret goes, and each linked pair of names after.
struct LinkedEdits {
    edits: Vec<(Range<usize>, String)>,
    carets: Vec<(CursorId, usize)>,
    after: Vec<(Range<usize>, Range<usize>)>,
}

/// Junction: after a multi-line paste with one caret, the edits that fix
/// the pasted lines' indents, given the text and the pasted range;
/// applied in the paste's undo step (IntelliJ's "Reformat on paste").
pub type PasteHook = Rc<dyn Fn(&Rope, Range<usize>) -> Vec<(Range<usize>, String)>>;

/// A mouse position resolved for a columnar (block) selection.
///
/// A position past the end of a short row has no glyph to land on, so `offset` clips to
/// that row's end and `columns_past_line_end` keeps what the clip dropped. Together they
/// say which column the pointer really reached, which is what a block spanning rows of
/// different lengths has to be measured in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct ColumnarPoint {
    offset: usize,
    columns_past_line_end: usize,
}

impl ColumnarPoint {
    pub(super) fn new(offset: usize, columns_past_line_end: usize) -> Self {
        Self {
            offset,
            columns_past_line_end,
        }
    }
}

/// The document and selections a paste was asked to replace, taken when the
/// `Paste` action ran so a clipboard read that resolves later can tell
/// whether it still applies. See [`InputBaseState::paste_target`].
#[derive(Debug, PartialEq)]
struct PasteTarget {
    document_revision: u64,
    selections: Vec<CursorSelection>,
}

/// The shared text-editing engine behind [`crate::input::InputState`],
/// [`crate::input::TextareaState`] and [`crate::input::EditorState`].
///
/// `M` is the mode marker: it carries no data and only decides which methods
/// exist, so an ordinary input cannot reach the editor's language features.
///
/// The three states are type aliases of this one, which is why this name is
/// public: an alias is only as usable as the type behind it, so hiding this
/// would leave `InputState` unable to do anything. Prefer naming the aliases
/// — write `InputState`, not `InputBaseState<InputMode>`.
pub struct InputBaseState<M: InputModeKind> {
    /// State only this mode needs. See [`InputModeKind::Extras`].
    pub(crate) extras: M::Extras,
    pub(super) focus_handle: FocusHandle,
    pub(super) mode: LayoutMode,
    pub(super) text: Rope,
    pub(super) display_map: DisplayMap,
    pub(super) undo_manager: UndoManager,
    pub(super) inline_tokens: Option<Box<super::inline_tokens::InlineTokenStore>>,
    pub(super) pending_token: Option<super::InlineToken>,
    pub(super) replaying_history: bool,
    pub(super) validated_token_edit: bool,
    pub(super) document_revision: u64,
    pub(super) token_presentation: super::InlineTokenPresentation,
    pub(super) token_layout_cache: Option<Box<super::token_presentation::TokenLayoutCache>>,
    /// Real per-frame bounds of the placed token elements, keyed by token
    /// start offset; used for hover payloads and stale-hover reconciliation.
    pub(super) token_bounds: std::collections::HashMap<usize, Bounds<Pixels>>,
    /// The currently hovered token: its entered span, last measured bounds,
    /// and UTF-16 range as of entry. Retained so hover exit can still be
    /// delivered when the token is removed, replaced, scrolled out, or
    /// disabled.
    pub(super) hovered_token: Option<super::token_presentation::HoverSnapshot>,
    pub(super) pending_token_hover_exits: Vec<super::token_presentation::HoverSnapshot>,
    /// The start offset of a pressed token, with the document revision and
    /// pointer position at the press.
    pub(super) pressed_token: Option<(usize, u64, Point<Pixels>)>,
    pub(super) search_session: super::SearchSession,
    /// Advances every time search is explicitly invoked. See
    /// [`InputBaseState::search_activation_revision`].
    pub(super) search_activation_revision: u64,
    pub(super) searchable: bool,
    pub(super) replaceable: bool,
    pub(super) soft_wrap: bool,
    pub(super) wrapping_indent: WrappingIndent,
    pub(super) scroll_beyond_last_line: Option<usize>,
    pub(super) cursor_surrounding_lines: Option<usize>,
    pub(super) blink_cursor: Entity<BlinkCursor>,
    pub(super) loading: bool,
    /// The cursors and selections.
    ///
    /// Always contains at least one selection where index 0 is the active cursor.
    pub(super) selections: Selections,
    /// Range for save the selected word, use to keep word range when drag move.
    pub(super) selected_word_range: Option<CursorSelection>,
    /// The marked range is the temporary insert text on IME typing.
    pub(super) ime_marked_range: Option<CursorSelection>,
    pub(super) last_layout: Option<LastLayout>,
    pub(super) last_cursor: Option<usize>,
    /// The input container bounds
    pub(super) input_bounds: Bounds<Pixels>,
    /// The text bounds
    pub(super) last_bounds: Option<Bounds<Pixels>>,
    pub(super) last_selected_range: Option<CursorSelection>,
    pub(super) selecting: bool,
    /// Anchor point of an in-progress columnar (block) selection.
    pub(super) column_select_start: Option<ColumnarPoint>,
    /// Junction: the selections a Ctrl+Alt+Shift drag's block is added to
    /// (IntelliJ's `EditorAddRectangularSelectionOnMouseDrag`).
    pub(super) column_add_base: Option<Vec<CursorSelection>>,
    /// Junction: the last single Alt+Shift+click added a caret, so its
    /// double / triple click selects a word / line for that caret alone
    /// (IntelliJ's `myLastPressCreatedCaret`).
    pub(super) last_press_created_caret: bool,
    /// Junction: the continuation indent Enter adds for another attribute
    /// of a start tag spanning lines (Code Style's Continuation indent);
    /// `None` adds one indent level.
    pub(super) markup_continuation: Option<String>,
    /// Junction: the continuation indent Enter adds after a line that
    /// leaves its statement unfinished (Java / Kotlin); `None` adds none.
    pub(super) code_continuation: Option<String>,
    /// Junction: where the last keystroke typed a `$` inside a Kotlin
    /// string, so a `{` right after it closes the template even before an
    /// identifier (KotlinTypedHandler's `PREVIOUS_IN_STRING_DOLLAR_TYPED_OFFSET_KEY`).
    pub(super) kotlin_typed_dollar: Option<usize>,
    /// Junction: whether a declaration's parameters, and a record header's
    /// components, line up with the first one (ALIGN_MULTILINE_PARAMETERS /
    /// ALIGN_MULTILINE_RECORDS).
    pub(super) align_parameters: [bool; 2],
    /// Junction: what Enter adds after a declaration's parameter when they
    /// don't line up; `None` adds a level.
    pub(super) parameter_indent: Option<String>,
    /// Junction: whether a call's arguments line up with the first one
    /// (Java's ALIGN_MULTILINE_PARAMETERS_IN_CALLS).
    pub(super) align_arguments: bool,
    /// Junction: whether Java's `case` labels go a level in from their
    /// `switch` (INDENT_CASE_FROM_SWITCH).
    pub(super) indent_case: bool,
    /// Junction: see [`PasteHook`].
    pub(super) paste_hook: Option<PasteHook>,
    /// Junction: IntelliJ's Overwrite mode (Insert): typed text replaces the
    /// characters after the caret.
    pub(super) overwrite: bool,
    /// Junction: IntelliJ's Column Selection Mode (Alt+Shift+Insert): a drag
    /// and Shift+arrows select a block.
    pub(super) column_mode: bool,
    /// Junction: the block Shift+arrows grow in Column Selection Mode, as
    /// display (row, column) of its anchor and head, and the selections it
    /// made; another selection starts a new block.
    pub(super) column_keys: Option<((usize, usize), (usize, usize), Vec<Range<usize>>)>,
    /// Junction: the app's say in what a typed character becomes.
    pub(super) typed_hook: Option<TypedHook>,
    /// Junction: see [`LinkedNames`].
    pub(super) linked_names: Option<LinkedNames>,
    /// Junction: each name being edited and its linked one, kept from edit
    /// to edit (IntelliJ's range markers), so they stay linked through
    /// an empty name (`<|></>`).
    pub(super) linked_ranges: Vec<(Range<usize>, Range<usize>)>,
    /// Junction: IntelliJ's Smart Keys "Insert paired brackets" and "Insert
    /// pair quote": which auto-closing pairs are inserted, typed over and
    /// deleted together.
    pub(super) pair_brackets: bool,
    pub(super) pair_quotes: bool,
    /// Junction: see [`Self::set_kotlin_data_class_val`].
    pub(super) kotlin_data_class_val: bool,
    /// Junction: Smart Keys "Home moves caret to first non-whitespace
    /// character".
    pub(super) smart_home: bool,
    /// Junction: Smart Keys "Surround selection on typing quote or brace".
    pub(super) surround_selection: bool,
    /// Junction: Smart Keys "Jump outside closing bracket/quote with Tab
    /// when typing".
    pub(super) tab_out: bool,
    /// Junction: Smart Keys "Unindent on Backspace".
    pub(super) smart_backspace: SmartBackspace,
    /// Junction: Smart Keys "Insert pair '}'".
    pub(super) insert_pair_brace: bool,
    /// Junction: Smart Keys "End on blank line moves caret to indent
    /// position".
    pub(super) smart_end: bool,
    /// The selection a long press made, with its handles and edit menu.
    pub(super) touch_selection: super::touch::TouchSelection,
    pub(crate) disabled: bool,
    pub(crate) readonly: bool,
    pub(crate) text_align: TextAlign,
    pub(super) masked: bool,
    pub(super) clean_on_escape: bool,
    pub(super) submit_on_enter: bool,
    pub(super) show_whitespaces: bool,
    /// This flag tells the renderer to prefer the end of the current visual line.
    pub(crate) cursor_line_end_affinity: bool,
    pub(super) pattern: Option<regex::Regex>,
    pub(super) validate: Option<Box<dyn Fn(&str, &mut App) -> bool + 'static>>,
    /// The step strategy for [`super::NumberInput`] to increment/decrement.
    /// See [`Self::step`] and [`Self::step_by`].
    pub(crate) number_step: Option<NumberStep>,
    /// The minimum value for [`super::NumberInput`]. See [`Self::min`].
    pub(crate) number_min: Option<f64>,
    /// The maximum value for [`super::NumberInput`]. See [`Self::max`].
    pub(crate) number_max: Option<f64>,
    pub(crate) scroll_handle: ScrollHandle,
    /// The deferred scroll offset to apply on next layout.
    pub(crate) deferred_scroll_offset: Option<Point<Pixels>>,
    /// Junction: a scroll to the caret waiting for the next layout, see
    /// `scroll_caret_on_layout`.
    pub(crate) pending_center: Option<CaretScroll>,
    /// Junction: how much of the viewport's top the application covers
    /// (Sticky Lines), kept clear of the caret when scrolling to it.
    pub(crate) top_inset: Pixels,
    /// The size of the scrollable content.
    pub(crate) scroll_size: gpui::Size<Pixels>,
    pub(super) editor_scrollbar_snapshot: Cell<Option<EditorScrollbarSnapshot>>,
    /// The unwrapped width of the longest line and what it was measured for.
    pub(super) longest_line_width: Cell<Option<(LongestLineKey, Pixels)>>,
    pub(super) editor_paddings: Edges<Pixels>,
    /// Junction: room in the gutter between the line numbers and the fold
    /// icons, where the host paints its own icons (IntelliJ's gutter icons).
    pub(super) gutter_extra: Pixels,
    /// The style this state paints with: what was projected onto it, with
    /// every colour left unset resolved from the palette that is current. It
    /// is rebuilt at the top of every render, which is what keeps it current
    /// when the palette changes after the state was built.
    pub(super) editor_style: InputEditorStyle,
    /// What a consumer projected, kept verbatim so that resolution never
    /// consumes its own output: resolving in place would fill the unset
    /// colours once and then never see them as unset again, which is the same
    /// freeze in a different place.
    projected_editor_style: InputEditorStyle,

    /// The mask pattern for formatting the input text
    pub(crate) mask_pattern: MaskPattern,
    /// Whether the `mask_pattern` was explicitly set (via [`Self::mask_pattern`]
    /// or [`Self::set_mask_pattern`]), to let [`super::NumberInput`] only apply
    /// its default mask when the user has not made an explicit choice.
    pub(super) mask_pattern_set: bool,
    pub(super) placeholder: SharedString,

    /// Diagnostic currently requested by pointer hover; applications render it.
    pub(crate) diagnostic_popover: Option<Rc<crate::input::DiagnosticPopoverState>>,

    context_menu_handler: Option<
        Rc<dyn Fn(NativeMenu, InputContextMenuCapabilities, Point<Pixels>, &mut Window, &mut App)>,
    >,
    pending_context_menu: Option<(Point<Pixels>, usize)>,

    /// Whether the context menu that shows on right-click is enabled.
    ///
    pub(super) enable_context_menu: bool,

    /// A flag to indicate if we are currently inserting a completion item.
    pub(super) completion_inserting: bool,
    pub(super) overlay_action_handler: Option<
        Rc<
            dyn Fn(
                super::InputOverlayKind,
                Box<dyn Action>,
                &mut Window,
                &mut Context<InputBaseState<M>>,
            ) -> bool,
        >,
    >,

    /// A flag to indicate if we have a pending update to the text.
    ///
    /// If true, will call some update (for example LSP, Syntax Highlight) before render.
    _pending_update: bool,
    /// Junction: start lines of the ranges folded once the text's fold
    /// ranges are known (IntelliJ's Code Folding › Fold by default).
    default_folds: Vec<usize>,
    /// A flag to indicate if we should ignore the next completion event.
    pub(super) silent_replace_text: bool,
    /// A flag to indicate if we should emit InputEvents.
    pub(super) emit_events: bool,

    _subscriptions: Vec<Subscription>,

    pub(super) auto_scroll: AutoScroll,
}

/// Read-only styling data exposed to presentation facades.
///
/// The fields are private and read through the methods below, so that a new
/// one can be added without breaking the facades.
#[derive(Clone)]
pub struct InputPresentation {
    focus_handle: FocusHandle,
    disabled: bool,
    readonly: bool,
    loading: bool,
    masked: bool,
    multi_line: bool,
    code_editor: bool,
    text_align: TextAlign,
    placeholder: SharedString,
    mask_placeholder: Option<String>,
}

impl InputPresentation {
    pub fn focus_handle(&self) -> &FocusHandle {
        &self.focus_handle
    }

    pub fn is_disabled(&self) -> bool {
        self.disabled
    }

    pub fn is_readonly(&self) -> bool {
        self.readonly
    }

    /// Returns true if the user is allowed to change the text.
    ///
    /// See also: [`InputBaseState::is_editable`].
    pub fn is_editable(&self) -> bool {
        !self.disabled && !self.readonly
    }

    pub fn is_loading(&self) -> bool {
        self.loading
    }

    pub fn is_masked(&self) -> bool {
        self.masked
    }

    pub fn is_multi_line(&self) -> bool {
        self.multi_line
    }

    pub fn is_code_editor(&self) -> bool {
        self.code_editor
    }

    pub fn text_align(&self) -> TextAlign {
        self.text_align
    }

    pub fn placeholder(&self) -> &SharedString {
        &self.placeholder
    }

    /// The placeholder derived from the mask pattern, e.g.: `(___) ___-____`.
    pub fn mask_placeholder(&self) -> Option<&str> {
        self.mask_placeholder.as_deref()
    }
}

impl<M: InputModeKind> EventEmitter<InputEvent> for InputBaseState<M> {}

impl<M: InputModeKind> InputBaseState<M> {
    #[doc(hidden)]
    pub fn cursor_layout(&self) -> Option<(Bounds<Pixels>, Pixels)> {
        let layout = self.last_layout.as_ref()?;
        Some((layout.cursor_bounds?, layout.line_height))
    }

    /// Junction: the size of the editor font as last laid out, so the
    /// completion lookup can use it as IntelliJ's `LookupCellRenderer` does.
    pub fn font_size(&self) -> Option<Pixels> {
        self.last_layout.as_ref().map(|layout| layout.font_size)
    }

    pub fn input_bounds(&self) -> Bounds<Pixels> {
        self.input_bounds
    }

    pub fn text_bounds(&self) -> Option<Bounds<Pixels>> {
        self.last_bounds
    }

    pub fn diagnostic_popover(&self) -> Option<Rc<crate::input::DiagnosticPopoverState>> {
        self.diagnostic_popover.clone()
    }

    pub fn presentation(&self) -> InputPresentation {
        InputPresentation {
            focus_handle: self.focus_handle.clone(),
            disabled: self.disabled,
            readonly: self.readonly,
            loading: self.loading,
            masked: self.masked,
            multi_line: self.is_multi_line(),
            code_editor: self.is_code_editor(),
            text_align: self.text_align,
            placeholder: self.placeholder.clone(),
            mask_placeholder: self.mask_pattern.placeholder(),
        }
    }

    /// Whether this input spans more than one line.
    ///
    /// Answered by the mode marker, which is fixed when the state is built.
    /// [`LayoutMode`] holds the row counts and growth policy, not the kind.
    #[inline]
    /// Whether this input paints scrollbars.
    ///
    /// Only a multi-line input can scroll: a single-line input keeps its
    /// caret in view by moving its own offset, and never has a viewport a
    /// user could drag. Adding the editor scrollbar to every input put a
    /// thumb inside every text field, which is a control the field does not
    /// have.
    pub(crate) fn shows_scrollbar(&self) -> bool {
        self.is_multi_line()
    }

    pub fn is_multi_line(&self) -> bool {
        M::MULTI_LINE
    }

    /// Whether this input is a single-line text field. See [`Self::is_multi_line`].
    #[inline]
    pub fn is_single_line(&self) -> bool {
        !M::MULTI_LINE
    }

    /// Whether this input is a source-code editor.
    #[inline]
    pub fn is_code_editor(&self) -> bool {
        M::CODE_EDITOR
    }

    /// Whether the user is allowed to copy the selection out.
    ///
    /// A masked input keeps its value out of the clipboard.
    pub fn is_copyable(&self) -> bool {
        self.selections.iter().any(|sel| !sel.is_empty()) && !self.masked
    }

    pub fn context_menu_capabilities(&self) -> InputContextMenuCapabilities {
        let (go_to_definition, code_actions) = self.extras.context_menu_capabilities();
        InputContextMenuCapabilities::new()
            .disabled(self.disabled)
            .readonly(self.readonly)
            .code_editor(self.is_code_editor())
            .selection(!self.active_selection().is_empty())
            .masked(self.masked)
            .go_to_definition(go_to_definition)
            .code_actions(code_actions)
            .cursor_line(self.cursor_position().line as usize)
    }

    pub fn set_text_align(&mut self, text_align: TextAlign, cx: &mut Context<Self>) {
        if !self.is_single_line() || self.text_align == text_align {
            return;
        }

        self.text_align = text_align;
        cx.notify();
    }

    /// Flip the password mask.
    ///
    /// Setting the mask is a single-line method, but flipping it stays here:
    /// the reveal button is rendered from the generic path, and it can only be
    /// switched on through [`crate::input::InputState`] anyway.
    pub fn toggle_masked(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.masked = !self.masked;
        cx.notify();
    }

    pub fn on_context_menu(
        &mut self,
        handler: Rc<
            dyn Fn(NativeMenu, InputContextMenuCapabilities, Point<Pixels>, &mut Window, &mut App),
        >,
    ) {
        self.context_menu_handler = Some(handler);
    }

    /// Build the engine. Each mode's own `new` sets its layout on top of this.
    fn new_in_mode(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus_handle = cx.focus_handle().tab_stop(true);
        let blink_cursor = cx.new(|_| BlinkCursor::new());
        let undo_manager = UndoManager::new();

        let _subscriptions = vec![
            // Key bindings can consume events before on_key_down. Observe input
            // before action dispatch so every keystroke resets the blink delay.
            cx.intercept_keystrokes({
                let focus_handle = focus_handle.clone();
                let blink_cursor = blink_cursor.downgrade();
                move |_, window, cx| {
                    if focus_handle.is_focused(window) {
                        _ = blink_cursor.update(cx, |cursor, cx| cursor.pause(cx));
                    }
                }
            }),
            // Observe the blink cursor to repaint the view when it changes.
            // An input that never got the focus `focus()` asked for (another
            // element took it in the same turn, or the input isn't drawn)
            // gets no blur to stop its blink; the loop would repaint the
            // window twice a second for nothing, so it stops here.
            cx.observe_in(&blink_cursor, window, |input, cursor, window, cx| {
                if input.focus_handle.is_focused(window) || M::is_context_menu_open(input, cx) {
                    cx.notify();
                } else if cursor.read(cx).is_blinking() {
                    cursor.update(cx, |cursor, cx| cursor.stop(cx));
                }
            }),
            // Blink the cursor when the window is active, pause when it's not.
            cx.observe_window_activation(window, |input, window, cx| {
                if window.is_window_active() {
                    let focus_handle = input.focus_handle.clone();
                    if focus_handle.is_focused(window) {
                        input.blink_cursor.update(cx, |blink_cursor, cx| {
                            blink_cursor.start(cx);
                        });
                    }
                }
            }),
            cx.on_focus(&focus_handle, window, Self::on_focus),
            cx.on_blur(&focus_handle, window, Self::on_blur),
        ];

        let text_style = window.text_style();

        Self {
            extras: M::Extras::default(),
            focus_handle: focus_handle.clone(),
            text: "".into(),
            display_map: DisplayMap::new(text_style.font(), window.rem_size(), None),
            search_session: super::SearchSession::default(),
            search_activation_revision: 0,
            searchable: false,
            replaceable: true,
            soft_wrap: true,
            wrapping_indent: WrappingIndent::default(),
            scroll_beyond_last_line: None,
            cursor_surrounding_lines: None,
            blink_cursor,
            undo_manager,
            inline_tokens: None,
            pending_token: None,
            replaying_history: false,
            validated_token_edit: false,
            document_revision: 0,
            token_presentation: Default::default(),
            token_bounds: Default::default(),
            hovered_token: None,
            pending_token_hover_exits: Vec::new(),
            token_layout_cache: None,
            pressed_token: None,
            selections: Selections::default(),
            selected_word_range: None,
            ime_marked_range: None,
            input_bounds: Bounds::default(),
            selecting: false,
            touch_selection: Default::default(),
            disabled: false,
            readonly: false,
            text_align: TextAlign::Left,
            masked: false,
            clean_on_escape: false,
            submit_on_enter: false,
            show_whitespaces: false,
            loading: false,
            pattern: None,
            validate: None,
            number_step: Some(NumberStep::Fixed(1.)),
            number_min: None,
            number_max: None,
            mode: LayoutMode::default(),
            last_layout: None,
            last_bounds: None,
            last_selected_range: None,
            column_select_start: None,
            column_add_base: None,
            last_press_created_caret: false,
            markup_continuation: None,
            code_continuation: None,
            kotlin_typed_dollar: None,
            align_parameters: [false; 2],
            parameter_indent: None,
            align_arguments: false,
            indent_case: true,
            paste_hook: None,
            overwrite: false,
            column_mode: false,
            column_keys: None,
            typed_hook: None,
            linked_names: None,
            linked_ranges: Vec::new(),
            pair_brackets: true,
            pair_quotes: true,
            kotlin_data_class_val: true,
            smart_home: true,
            surround_selection: true,
            tab_out: true,
            smart_backspace: SmartBackspace::default(),
            insert_pair_brace: true,
            smart_end: true,
            last_cursor: None,
            scroll_handle: ScrollHandle::new(),
            scroll_size: gpui::size(px(0.), px(0.)),
            editor_scrollbar_snapshot: Cell::new(None),
            longest_line_width: Cell::new(None),
            editor_paddings: Edges::default(),
            gutter_extra: px(0.),
            deferred_scroll_offset: None,
            pending_center: None,
            top_inset: px(0.),
            placeholder: SharedString::default(),
            mask_pattern: MaskPattern::default(),
            mask_pattern_set: false,
            editor_style: InputEditorStyle::default(),
            projected_editor_style: InputEditorStyle::default(),
            diagnostic_popover: None,
            context_menu_handler: None,
            pending_context_menu: None,
            enable_context_menu: true,
            completion_inserting: false,
            overlay_action_handler: None,
            silent_replace_text: false,
            emit_events: true,
            _subscriptions,
            _pending_update: false,
            default_folds: Vec::new(),
            cursor_line_end_affinity: false,
            auto_scroll: AutoScroll::default(),
        }
    }

    /// Sets whether the context menu that shows on right-click is enabled.
    ///
    /// The context menu is enabled by default. Disabling it turns off the
    /// right-click menu entirely, including a custom menu set on the element.
    /// A custom menu already replaces the built-in one, so keep this enabled
    /// to show only your own items.
    pub fn context_menu(mut self, enable: bool) -> Self {
        self.enable_context_menu = enable;
        self
    }

    pub fn set_context_menu_enabled(&mut self, enabled: bool) {
        self.enable_context_menu = enabled;
    }

    /// Set whether search UI allows replacement, default is true.
    #[doc(hidden)]
    pub fn replaceable(mut self, allow: bool) -> Self {
        self.replaceable = allow;
        self
    }

    /// Set placeholder
    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    /// Set highlighter language for for [`LayoutMode::CodeEditor`] mode.
    pub fn set_highlighter(
        &mut self,
        new_language: impl Into<SharedString>,
        cx: &mut Context<Self>,
    ) {
        match &mut self.mode {
            LayoutMode::CodeEditor {
                language,
                highlighter,
                ..
            } => {
                language.set_name(new_language.into());
                *highlighter.borrow_mut() = None;
            }
            _ => {}
        }
        self.refresh(cx);
    }

    fn reset_highlighter(&mut self, cx: &mut Context<Self>) {
        match &mut self.mode {
            LayoutMode::CodeEditor { highlighter, .. } => {
                *highlighter.borrow_mut() = None;
            }
            _ => {}
        }
        cx.notify();
    }

    /// Install the parser/highlighter adapter used by code-editor mode.
    pub fn set_highlighter_factory(
        &mut self,
        factory: InputHighlighterFactory,
        cx: &mut Context<Self>,
    ) {
        self.mode.set_highlighter_factory(factory);
        self._pending_update = true;
        self.token_layout_cache = None;
        cx.notify();
    }

    /// Install a default adapter without replacing an application-provided one.
    pub fn ensure_highlighter_factory(&mut self, factory: InputHighlighterFactory) {
        self.mode.ensure_highlighter_factory(factory);
    }

    /// Junction: the colors the editor paints with.
    pub fn editor_style(&self) -> &InputEditorStyle {
        &self.editor_style
    }

    /// Junction: the syntax highlighting of `range` (byte offsets), as
    /// the editor paints it; empty for plain text.
    pub fn syntax_styles(&self, range: Range<usize>) -> Vec<(Range<usize>, gpui::HighlightStyle)> {
        let Some(highlighter) = self.mode.highlighter() else { return Vec::new() };
        let highlighter = highlighter.borrow();
        let Some(highlighter) = highlighter.as_ref() else { return Vec::new() };
        highlighter.styles(&range, self.editor_style.highlight_styles.as_ref())
    }

    pub fn set_editor_style(&mut self, style: InputEditorStyle) {
        self.editor_style = style.clone();
        self.projected_editor_style = style;
    }

    /// Set presentation padding for multi-line text and its scrollbar layout.
    #[doc(hidden)]
    pub fn set_editor_paddings(&mut self, paddings: Edges<Pixels>) {
        self.editor_paddings = paddings;
    }

    /// Junction: the left edge of the room [`Self::set_gutter_extra`]
    /// reserved, in window coordinates, as last laid out.
    pub fn gutter_extra_left(&self) -> Option<Pixels> {
        let layout = self.last_layout.as_ref()?;
        let fold = if self.mode.is_folding() { super::element::FOLD_ICON_HITBOX_WIDTH } else { px(0.) };
        Some(self.input_bounds.origin.x + layout.line_number_width - super::element::LINE_NUMBER_RIGHT_MARGIN - fold - self.gutter_extra)
    }

    /// Junction: the room reserved after the line numbers.
    pub fn gutter_extra(&self) -> Pixels {
        self.gutter_extra
    }

    /// Junction: reserves `width` in the gutter after the line numbers.
    pub fn set_gutter_extra(&mut self, width: Pixels, cx: &mut Context<Self>) {
        if self.gutter_extra != width {
            self.gutter_extra = width;
            cx.notify();
        }
    }

    pub fn apply_highlighter_fold_candidates(
        &mut self,
        candidates: Vec<crate::input::FoldRange>,
        cx: &mut Context<Self>,
    ) {
        if self.mode.is_folding() {
            self.display_map.set_fold_candidates_in(&self.text, candidates);
            // The background parse is the tree's first: fold by default now.
            self.apply_default_folds();
            self.default_folds.clear();
        }
        cx.notify();
    }

    /// Junction: folds the [`Self::fold_by_default`] ranges once the text
    /// has fold ranges; until then (a big file still parsing in the
    /// background) they wait.
    fn apply_default_folds(&mut self) {
        if self.default_folds.is_empty() || self.display_map.fold_candidates().is_empty() {
            return;
        }
        for line in std::mem::take(&mut self.default_folds) {
            if self.display_map.fold_candidates().iter().any(|f| f.start_line == line) {
                self.display_map.set_folded(line, true);
            }
        }
    }

    #[inline]
    pub fn diagnostics(&self) -> Option<&DiagnosticSet> {
        self.mode.diagnostics()
    }

    #[inline]
    pub fn diagnostics_mut(&mut self) -> Option<&mut DiagnosticSet> {
        self.mode.diagnostics_mut()
    }

    /// Set placeholder
    pub fn set_placeholder(
        &mut self,
        placeholder: impl Into<SharedString>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.placeholder = placeholder.into();
        cx.notify();
    }

    /// Find which line and sub-line the given offset belongs to, along with the position within that sub-line.
    ///
    /// Returns:
    ///
    /// - The index of the line (zero-based) containing the offset.
    /// - The index of the sub-line (zero-based) within the line containing the offset.
    /// - The position of the offset.
    pub(super) fn line_and_position_for_offset(
        &self,
        offset: usize,
    ) -> (usize, usize, Option<Point<Pixels>>) {
        let Some(last_layout) = &self.last_layout else {
            return (0, 0, None);
        };
        let line_height = last_layout.line_height;

        let mut y_offset = last_layout.visible_top;
        for (vi, line) in last_layout.lines.iter().enumerate() {
            let prev_lines_offset = last_layout.visible_line_byte_offsets[vi];
            let local_offset = offset.saturating_sub(prev_lines_offset);
            if let Some(pos) = line.position_for_index(local_offset, last_layout, false) {
                let sub_line_index = (pos.y / line_height) as usize;
                let adjusted_pos = point(pos.x + last_layout.line_number_width, pos.y + y_offset);
                return (vi, sub_line_index, Some(adjusted_pos));
            }

            y_offset += line.size(line_height).height;
        }
        (0, 0, None)
    }

    /// Set the value of the input field: plain text, or [`InputContent`] to
    /// restore text together with its inline tokens. Editing history is
    /// cleared and no [`InputEvent::Change`] is emitted.
    ///
    /// For single-line inputs the caret is placed at the end of the text while
    /// the view is scrolled back to the start, so a long value shows its
    /// beginning instead of its tail (matching HTML `<input>`). Multi-line
    /// inputs reset the selection to `0..0`.
    pub fn set_value(
        &mut self,
        value: impl Into<super::InputContent>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let content = value.into();
        self.inline_tokens = None;
        self.undo_manager.set_ignoring(true);
        self.emit_events = false;
        self.replace_text(content.text().clone(), window, cx);
        self.install_tokens(content);
        self.undo_manager.set_ignoring(false);
        self.emit_events = true;

        self.reset_selection();
        self.reset_lsp_state();
        self.reset_scroll_to_start();

        self.undo_manager.clear();
        cx.notify();
    }

    /// Replace the entire text content while preserving undo history.
    ///
    /// Unlike [`set_value`](Self::set_value), this method records the
    /// replacement in the undo stack, allowing the user to undo/redo
    /// the change. The selection is placed at the end of the new text
    /// for single-line inputs, or cleared (0..0) for multi-line inputs.
    ///
    /// Use this when programmatically replacing the full text but the
    /// user should still be able to undo the operation — e.g. formatting.
    pub fn replace_all(
        &mut self,
        text: impl Into<SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.replace_text(text, window, cx);
        self.reset_selection();
        self.reset_lsp_state();
        self.reset_scroll_to_start();

        cx.notify();
    }

    /// Perform `f` with the user-facing edit restrictions lifted.
    ///
    /// The `disabled` and `readonly` modes only reject the changes made by the
    /// user, the programmatic APIs must always be able to update the text.
    pub(super) fn with_edits_allowed(&mut self, f: impl FnOnce(&mut Self)) {
        let (was_disabled, was_readonly) = (self.disabled, self.readonly);
        (self.disabled, self.readonly) = (false, false);
        f(self);
        (self.disabled, self.readonly) = (was_disabled, was_readonly);
    }

    /// Insert text at the current cursor position.
    ///
    /// And the cursor will be moved to the end of inserted text.
    pub fn insert(
        &mut self,
        text: impl Into<SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let text: SharedString = text.into();
        self.with_edits_allowed(|this| {
            this.undo_manager.set_pending_intent(EditIntent::Atomic);
            let range_utf16 = this.range_to_utf16(&(this.cursor()..this.cursor()));
            this.replace_text_in_range_silent(Some(range_utf16), &text, window, cx);
            let end = this.active_selection().end;
            this.set_cursor_to(end);
        });
    }

    /// Replace text at the current cursor position.
    ///
    /// And the cursor will be moved to the end of replaced text.
    pub fn replace(
        &mut self,
        text: impl Into<SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let text: SharedString = text.into();
        self.with_edits_allowed(|this| {
            this.undo_manager.set_pending_intent(EditIntent::Atomic);
            this.replace_text_in_range_silent(None, &text, window, cx);
            let end = this.active_selection().end;
            this.set_cursor_to(end);
        });
    }

    /// Junction: how many steps Undo has, for [`Self::join_undo_since`].
    pub fn undo_depth(&self) -> usize {
        self.undo_manager.depth()
    }

    /// Junction: what was edited since `depth` steps becomes one step, which
    /// Undo takes back leaving the caret at `caret`.
    pub fn join_undo_since(&mut self, depth: usize, caret: usize) {
        self.undo_manager.join_since(depth, (caret..caret).into());
    }

    /// Junction: replaces `range`, not selecting it first, so that Undo puts
    /// the caret back where the user had it. The caret goes after the text.
    pub fn edit_range(
        &mut self,
        range: std::ops::Range<usize>,
        text: impl Into<SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let text: SharedString = text.into();
        self.with_edits_allowed(|this| {
            this.undo_manager.set_pending_intent(EditIntent::Atomic);
            let range_utf16 = this.range_to_utf16(&range);
            this.replace_text_in_range_silent(Some(range_utf16), &text, window, cx);
            let end = this.active_selection().end;
            this.set_cursor_to(end);
        });
    }

    fn replace_text(
        &mut self,
        text: impl Into<SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let text: SharedString = text.into();
        self.with_edits_allowed(|this| {
            this.undo_manager.set_pending_intent(EditIntent::Atomic);
            let range = 0..this.text.chars().map(|c| c.len_utf16()).sum();
            this.replace_text_in_range_silent(Some(range), &text, window, cx);
            this.reset_highlighter(cx);
        });
    }

    fn reset_selection(&mut self) {
        self.selections.remove_all_but_active();

        // For single-line inputs the caret is placed at the end of the text
        // (matching HTML `<input>`); multi-line inputs reset the selection to
        // `0..0`.
        if self.is_single_line() {
            let end = self.text.len();
            self.set_cursor_to(end);
        } else {
            self.active_selection_mut().clear();
        }
    }

    fn reset_lsp_state(&mut self) {
        if self.is_code_editor() {
            self._pending_update = true;
            M::reset_language_features(self);
        }
    }

    fn reset_scroll_to_start(&mut self) {
        // Move scroll to the start. For single-line the caret is at the end, so
        // override the cursor-follow scroll for the next painted frame to keep
        // the start visible; the deferred offset is consumed during that paint.
        self.scroll_handle.set_offset(point(px(0.), px(0.)));
        if self.is_single_line() {
            self.deferred_scroll_offset = Some(point(px(0.), px(0.)));
        }
    }

    /// Set with disabled mode.
    ///
    /// See also: [`Self::set_disabled`].
    #[allow(unused)]
    pub(crate) fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn set_disabled(&mut self, disabled: bool, cx: &mut Context<Self>) {
        if self.disabled == disabled {
            return;
        }

        self.disabled = disabled;
        if disabled {
            M::hide_context_menu(self, cx);
            M::clear_inline_completion(self, cx);
        }
        cx.notify();
    }

    /// Set with read-only mode.
    ///
    /// Unlike [`Self::disabled`], a read-only input keeps the normal appearance,
    /// focus, cursor, selection and copy behavior, it only rejects any change
    /// of the text made by the user.
    ///
    /// See also: [`Self::set_readonly`].
    #[allow(unused)]
    pub(crate) fn readonly(mut self, readonly: bool) -> Self {
        self.readonly = readonly;
        self
    }

    pub fn set_readonly(&mut self, readonly: bool, cx: &mut Context<Self>) {
        if self.readonly == readonly {
            return;
        }

        self.readonly = readonly;
        if readonly {
            M::hide_context_menu(self, cx);
            M::clear_inline_completion(self, cx);
            self.search_session.replace_mode = false;
        }
        cx.notify();
    }

    /// Returns true if the user is allowed to change the text.
    ///
    /// This is false when the input is `disabled` or `readonly`, the programmatic
    /// APIs (e.g.: [`Self::set_value`], [`Self::insert`]) are not limited by this.
    pub fn is_editable(&self) -> bool {
        !self.disabled && !self.readonly
    }

    /// Junction: tell the owner that a user edit was rejected because the
    /// input is `readonly` (not `disabled`), so it can say so like
    /// IntelliJ's "File is read-only" hint.
    pub(crate) fn reject_readonly_edit(&self, cx: &mut Context<Self>) {
        if self.readonly && !self.disabled {
            cx.emit(InputEvent::ReadOnlyEdit);
        }
    }

    /// Set true to clear the input by pressing Escape key.
    pub fn clean_on_escape(mut self) -> Self {
        self.clean_on_escape = true;
        self
    }

    pub fn set_clean_on_escape(&mut self, clean: bool) {
        self.clean_on_escape = clean;
    }

    /// Set true to treat `Enter` as a submit action in multi-line mode,
    /// while `Shift+Enter` inserts a newline.
    ///
    /// Default is `false` (both `Enter` and `Shift+Enter` insert a newline).
    #[doc(hidden)]
    pub fn submit_on_enter(mut self, submit: bool) -> Self {
        self.submit_on_enter = submit;
        self
    }

    pub fn set_submit_on_enter(&mut self, submit: bool, cx: &mut Context<Self>) {
        self.submit_on_enter = submit;
        cx.notify();
    }

    /// Set whether to show whitespace characters.
    #[doc(hidden)]
    pub fn show_whitespaces(mut self, show: bool) -> Self {
        self.show_whitespaces = show;
        self
    }

    /// Update whether to show whitespace characters.
    pub fn set_show_whitespaces(&mut self, show: bool, _: &mut Window, cx: &mut Context<Self>) {
        self.show_whitespaces = show;
        cx.notify();
    }

    /// Empty rows reserved below the last line of content ("scroll
    /// beyond last line"), code-editor mode only. Mirrors VSCode's
    /// `editor.scrollBeyondLastLine` / Zed's `scroll_beyond_last_line`.
    ///
    /// - `None` (default): half the viewport, floored at
    ///   [`BOTTOM_MARGIN_ROWS`] line-heights.
    /// - `Some(0)`: no trailing space; the cursor sits flush with the
    ///   last row at scroll-max.
    /// - `Some(n)`: exactly `n` rows.
    pub fn scroll_beyond_last_line(mut self, rows: Option<usize>) -> Self {
        self.scroll_beyond_last_line = rows;
        self
    }

    /// Update [`Self::scroll_beyond_last_line`] after construction.
    pub fn set_scroll_beyond_last_line(
        &mut self,
        rows: Option<usize>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.scroll_beyond_last_line == rows {
            return;
        }
        self.scroll_beyond_last_line = rows;
        cx.notify();
    }

    /// Minimum number of lines the cursor is kept clear of the viewport's
    /// top/bottom edge before auto-scroll engages. Mirrors VSCode's
    /// `editor.cursorSurroundingLines` / Zed's `vertical_scroll_margin`.
    /// Orthogonal to [`Self::scroll_beyond_last_line`], which sizes the
    /// empty region; this controls the cursor's resting distance from the
    /// edge.
    ///
    /// - `None` (default): [`BOTTOM_MARGIN_ROWS`] lines, falling back to
    ///   one line on small viewports.
    /// - `Some(n)`: exactly `n` lines, clamped to half the viewport.
    pub fn cursor_surrounding_lines(mut self, lines: Option<usize>) -> Self {
        self.cursor_surrounding_lines = lines;
        self
    }

    /// Update [`Self::cursor_surrounding_lines`] after construction.
    pub fn set_cursor_surrounding_lines(
        &mut self,
        lines: Option<usize>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.cursor_surrounding_lines == lines {
            return;
        }
        self.cursor_surrounding_lines = lines;
        cx.notify();
    }

    /// Set the default value of the input field.
    pub fn default_value(mut self, value: impl Into<SharedString>) -> Self {
        let text: SharedString = value.into();
        self.text = Rope::from(self.normalize_input(&text).as_ref());
        if let Some(diagnostics) = self.mode.diagnostics_mut() {
            diagnostics.reset(&self.text)
        }
        // Note: We can't call display_map.set_text here because it needs cx.
        // The text will be set during prepare_if_need in element.rs
        self._pending_update = true;
        self
    }

    /// Junction: folds the ranges starting at these lines as soon as the
    /// text's fold ranges are known (IntelliJ's Fold by default: the file
    /// header, the imports). A line no range starts at is left alone.
    pub fn fold_by_default(mut self, lines: Vec<usize>) -> Self {
        self.default_folds = lines;
        self
    }

    /// Return the value of the input field as an owned string.
    ///
    /// The string is materialized on each call. See [`Self::text`] for the
    /// [`Rope`] the state owns, which is borrowed and costs nothing to read.
    pub fn value(&self) -> SharedString {
        // Junction: sized up front; `to_string` grows the buffer as it
        // goes, copying a long file several times over.
        let mut value = String::with_capacity(self.text.len());
        value.extend(self.text.chunks());
        SharedString::from(value)
    }

    /// Return the portion of the value within the input field that
    /// is selected by the user, as an owned string.
    ///
    /// The string is materialized on each call. See [`Self::selected_text`]
    /// for the same selection borrowed out of the [`Rope`] the state owns.
    pub fn selected_value(&self) -> SharedString {
        SharedString::new(self.selected_text().to_string())
    }

    /// Return the value without mask.
    pub fn unmask_value(&self) -> SharedString {
        self.mask_pattern.unmask(&self.text.to_string()).into()
    }

    /// Kept so existing render paths keep compiling.
    ///
    /// Configuration used to be collected by a facade and applied here; the
    /// state now configures itself, so this does nothing and can be deleted at
    /// the call site.
    #[doc(hidden)]
    pub fn prepare(&mut self, _: &mut Window, _: &mut Context<Self>) {}

    /// Return the text [`Rope`] of the input field.
    ///
    /// Borrowed from the state, so reading even a large document copies
    /// nothing. See [`Self::value`] when an owned string is wanted.
    pub fn text(&self) -> &Rope {
        &self.text
    }

    /// Return the (0-based) [`Position`] of the cursor.
    pub fn cursor_position(&self) -> Position {
        let offset = self.cursor();
        self.text.offset_to_position(offset)
    }

    /// Set (0-based) [`Position`] of the cursor.
    ///
    /// This will move the cursor to the specified line and column, and update the selection range.
    pub fn set_cursor_position(
        &mut self,
        position: impl Into<Position>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let position: Position = position.into();
        let offset = self.text.position_to_offset(&position);

        self.move_to(offset, None, cx);
        self.update_preferred_column();
        self.focus(window, cx);
    }

    /// Focus the input field.
    pub fn focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.focus_handle.focus(window, cx);
        self.blink_cursor.update(cx, |cursor, cx| {
            cursor.start(cx);
        });
    }

    /// Refresh the input, so the next render re-runs syntax highlighting and
    /// the LSP providers, not just a redraw.
    ///
    /// Assigning the `lsp` providers (or other render-affecting state) at
    /// runtime does not take effect until the text next changes. Call this
    /// afterwards to force the refresh on the next render.
    ///
    /// ```ignore
    /// input.update(cx, |state, cx| {
    ///     state.extras.lsp.hover_provider = Some(provider);
    ///     state.refresh(cx);
    /// });
    /// ```
    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        self._pending_update = true;
        cx.notify();
    }

    pub(super) fn select_left(&mut self, _: &SelectLeft, _: &mut Window, cx: &mut Context<Self>) {
        if self.column_mode && self.is_multi_line() {
            return self.grow_column_block(0, -1, cx);
        }
        self.undo_manager.break_transaction_coalescing();
        self.select_all_cursors_to(|s, sel| s.previous_boundary(sel.cursor_offset()), cx);
    }

    pub(super) fn select_right(&mut self, _: &SelectRight, _: &mut Window, cx: &mut Context<Self>) {
        if self.column_mode && self.is_multi_line() {
            return self.grow_column_block(0, 1, cx);
        }
        self.select_all_cursors_to(|s, sel| s.next_boundary(sel.cursor_offset()), cx);
    }

    pub(super) fn select_up(&mut self, _: &SelectUp, _: &mut Window, cx: &mut Context<Self>) {
        if self.column_mode && self.is_multi_line() {
            return self.grow_column_block(-1, 0, cx);
        }
        if self.is_single_line() {
            return;
        }
        self.select_all_cursors_to_with_affinity(
            |s, sel| {
                s.vertical_selection_target(
                    sel.cursor_offset(),
                    sel.column_anchor,
                    s.line_end_affinity_for(sel),
                    -1,
                )
            },
            true,
            cx,
        );
    }

    pub(super) fn select_down(&mut self, _: &SelectDown, _: &mut Window, cx: &mut Context<Self>) {
        if self.column_mode && self.is_multi_line() {
            return self.grow_column_block(1, 0, cx);
        }
        if self.is_single_line() {
            return;
        }
        self.select_all_cursors_to_with_affinity(
            |s, sel| {
                s.vertical_selection_target(
                    sel.cursor_offset(),
                    sel.column_anchor,
                    s.line_end_affinity_for(sel),
                    1,
                )
            },
            true,
            cx,
        );
    }

    pub(super) fn on_action_select_all(
        &mut self,
        _: &SelectAll,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.select_all(window, cx);
    }

    pub(super) fn select_to_start(
        &mut self,
        _: &SelectToStart,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.undo_manager.break_transaction_coalescing();
        self.select_all_cursors_to(|_, _| 0, cx);
    }

    pub(super) fn select_to_end(
        &mut self,
        _: &SelectToEnd,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.undo_manager.break_transaction_coalescing();
        let end = self.text.len();
        self.select_all_cursors_to(move |_, _| end, cx);
    }

    pub(super) fn select_to_start_of_line(
        &mut self,
        _: &SelectToStartOfLine,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.undo_manager.break_transaction_coalescing();
        self.select_all_cursors_to(
            |s, sel| s.smart_start_of_line_at(sel.cursor_offset(), s.line_end_affinity_for(sel)),
            cx,
        );
    }

    pub(super) fn select_to_end_of_line(
        &mut self,
        _: &SelectToEndOfLine,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.undo_manager.break_transaction_coalescing();
        self.select_all_cursors_to_with_affinity(
            |s, sel| {
                let affinity = s.line_end_affinity_for(sel);
                let end = s.smart_end_of_line_at(sel.cursor_offset(), affinity);
                (end, end == s.end_of_line_at(sel.cursor_offset(), affinity))
            },
            false,
            cx,
        );
    }

    pub(super) fn select_to_previous_word(
        &mut self,
        _: &SelectToPreviousWordStart,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.undo_manager.break_transaction_coalescing();
        self.select_all_cursors_to(
            |s, sel| s.previous_start_of_word_at(sel.cursor_offset()),
            cx,
        );
    }

    pub(super) fn select_to_next_word(
        &mut self,
        _: &SelectToNextWordEnd,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.undo_manager.break_transaction_coalescing();
        self.select_all_cursors_to(|s, sel| s.next_end_of_word_at(sel.cursor_offset()), cx);
    }

    /// Return the start offset of the previous word.
    /// Return the previous start offset of the word before `offset`.
    pub(super) fn previous_start_of_word_at(&self, offset: usize) -> usize {
        if self.masked {
            // The mask replaces every character, so the displayed text has no
            // word boundaries to move or delete by. Collapse the word to the
            // whole text.
            return 0;
        }

        let offset = self.offset_from_utf16(self.offset_to_utf16(offset));
        // FIXME: Avoid to_string
        let left_part = self.text.slice(0..offset).to_string();

        let target = UnicodeSegmentation::split_word_bound_indices(left_part.as_str())
            .rfind(|(_, s)| !s.trim_start().is_empty())
            .map(|(i, _)| i)
            .unwrap_or(0);
        self.token_boundary(target, Bias::Left)
    }

    /// Return the next end offset of the word after `offset`.
    pub(super) fn next_end_of_word_at(&self, offset: usize) -> usize {
        if self.masked {
            // See `previous_start_of_word_at`.
            return self.text.len();
        }

        let offset = self.offset_from_utf16(self.offset_to_utf16(offset));
        let right_part = self.text.slice(offset..self.text.len()).to_string();

        let target = UnicodeSegmentation::split_word_bound_indices(right_part.as_str())
            .find(|(_, s)| !s.trim_start().is_empty())
            .map(|(i, s)| offset + i + s.len())
            .unwrap_or(self.text.len());
        self.token_boundary(target, Bias::Right)
    }

    /// Get start of line byte offset for the given `offset`.
    ///
    /// When soft wrap is active, first press goes to visual line start,
    /// second press (already at visual start) goes to logical line start.
    pub(super) fn start_of_line_at(&self, offset: usize, line_end_affinity: bool) -> usize {
        if self.is_single_line() {
            return 0;
        }

        let row = self.text.offset_to_point(offset).row;
        let logical_start = self.text.line_start_offset(row);

        if self.soft_wrap && self.is_code_editor() {
            let wrap_point = self
                .display_map
                .offset_to_wrap_display_point_with_affinity(offset, line_end_affinity);
            if let Some(line) = self.display_map.line(row)
                && let Some(range) = line.wrapped_lines.get(wrap_point.local_row)
            {
                let visual_start = logical_start + range.start;
                if offset != visual_start {
                    return visual_start;
                }
            }
        }

        logical_start
    }

    /// Junction: Home in a code editor, IntelliJ's smart Home
    /// (`EditorActionUtil.moveCaretToLineStart`): the first non-whitespace
    /// character of the line, then column 0. At column 0 it goes to the
    /// line's text, or on a blank line to the indent of the nearest line
    /// above with text.
    pub(super) fn smart_start_of_line_at(&self, offset: usize, line_end_affinity: bool) -> usize {
        let start = self.start_of_line_at(offset, line_end_affinity);
        if !self.is_code_editor() || !self.smart_home {
            return start;
        }
        let start = self.step_out_of_collapsed_fold(start, offset);
        let row = self.text.offset_to_point(start).row;
        if start != self.text.line_start_offset(row) {
            // A soft-wrapped row's start.
            return start;
        }
        let indent = |row: usize| -> Option<usize> {
            let line_start = self.text.line_start_offset(row);
            let line = self.text.slice(line_start..self.text.line_end_offset(row)).to_string();
            let width = line.len() - line.trim_start_matches([' ', '\t']).len();
            (width < line.trim_end_matches(['\r', '\n']).len()).then_some(width)
        };
        let line_len = self.text.line_end_offset(row) - start;
        if offset == start {
            let column = (0..=row).rev().find_map(indent).unwrap_or(0);
            return start + column.min(line_len);
        }
        match indent(row) {
            Some(column) if start + column < offset => start + column,
            _ => start,
        }
    }

    /// Junction: End in a code editor, IntelliJ's
    /// `EditorActionUtil.moveCaretToLineEnd` with `ignoreTrailingWhitespace`:
    /// before the line's trailing whitespace, then the line's end.
    pub(super) fn smart_end_of_line_at(&self, offset: usize, line_end_affinity: bool) -> usize {
        let end = self.end_of_line_at(offset, line_end_affinity);
        if !self.is_code_editor() {
            return end;
        }
        let row = self.text.offset_to_point(end).row;
        if end != self.text.line_end_offset(row) {
            // A soft-wrapped row's end.
            return end;
        }
        let line_start = self.text.line_start_offset(row);
        let line = self.text.slice(line_start..end).to_string();
        let trimmed = line_start + line.trim_end_matches([' ', '\t']).len();
        // IntelliJ stops at a soft wrap: the whitespace must be on the row.
        if trimmed == end || trimmed == offset || trimmed < self.start_of_line_at(end, true) {
            end
        } else {
            trimmed
        }
    }

    /// Get end of line byte offset for the given `offset`.
    ///
    /// When soft wrap is active, first press goes to visual line end,
    /// second press (already at visual end) goes to logical line end.
    pub(super) fn end_of_line_at(&self, offset: usize, line_end_affinity: bool) -> usize {
        if self.is_single_line() {
            return self.text.len();
        }

        let row = self.text.offset_to_point(offset).row;
        let logical_start = self.text.line_start_offset(row);
        let logical_end = self.text.line_end_offset(row);

        if self.soft_wrap && self.is_code_editor() {
            // Use the row the caret is drawn on: at a wrap boundary the raw offset would name
            // the next row, and a second End press would keep walking down instead of falling
            // through to the logical line end.
            let wrap_point = self
                .display_map
                .offset_to_wrap_display_point_with_affinity(offset, line_end_affinity);
            if let Some(line) = self.display_map.line(row)
                && let Some(range) = line.wrapped_lines.get(wrap_point.local_row)
            {
                let visual_end = logical_start + range.end;
                if offset != visual_end {
                    return visual_end;
                }
            }
        }

        logical_end
    }

    /// Get indent string of next line.
    ///
    /// To get current and next line indent, to return more depth one.
    pub(super) fn indent_of_next_line(&mut self) -> String {
        self.indent_of_next_line_at(self.cursor())
    }

    /// Get indent string of the next line, relative to the given `offset`.
    /// Junction: for Enter at `offset` in markup, inside or right after a
    /// start tag that spans lines, the indent of the tag's line and whether
    /// the new line goes one level deeper (see `markup_enter_anchor`).
    fn markup_tag_indent(&self, rules: &crate::input::LanguageConfig, offset: usize) -> Option<(String, crate::input::language_config::TagIndent)> {
        if !rules.indentation_rules.as_ref().is_some_and(|r| r.split_on_enter) {
            return None;
        }
        const LOOKBACK_ROWS: usize = 200;
        let row = self.text.offset_to_point(offset).row;
        let from = self.text.line_start_offset(row.saturating_sub(LOOKBACK_ROWS));
        let before = self.text.slice(from..offset).to_string();
        let (lt, deeper) = rules.markup_enter_anchor(&before)?;
        let tag_line = before[..lt].rfind('\n').map_or(0, |i| i + 1);
        let indent = before[tag_line..].chars().take_while(|c| *c == ' ' || *c == '\t').collect();
        Some((indent, deeper))
    }

    /// Junction: the new line's indent for Enter at `offset` inside or
    /// right after a start tag spanning lines: lined up with the tag, a
    /// level deeper for a child, a continuation indent for an attribute.
    fn markup_enter_indent(&self, rules: &crate::input::LanguageConfig, offset: usize) -> Option<String> {
        use crate::input::language_config::TagIndent;
        let (mut indent, kind) = self.markup_tag_indent(rules, offset)?;
        match (kind, &self.markup_continuation) {
            (TagIndent::Align, _) => {}
            (TagIndent::Attribute, Some(continuation)) => indent.push_str(continuation),
            (TagIndent::Child | TagIndent::Attribute, _) => self.push_indent_unit(&mut indent),
        }
        Some(indent)
    }

    /// Junction: when `row` is the `}` closing the block of a Kotlin call
    /// chain's link (`.map {` … `}`), that link's row and the indent of the
    /// line the chain started on.
    fn closed_chain_link(&self, row: usize) -> Option<(usize, String)> {
        if self.mode.language_name() != "kotlin" {
            return None;
        }
        let line = |r: usize| self.text.slice(self.text.line_start_offset(r)..self.text.line_end_offset(r)).to_string();
        let width = |l: &str| l.len() - l.trim_start_matches([' ', '\t']).len();
        let chained = |l: &str| l.trim_start().starts_with('.') || l.trim_start().starts_with("?.");
        let closer = |l: &str| l.trim_start().starts_with(['}', ')']);
        let close = line(row);
        if !close.trim_start().starts_with('}') {
            return None;
        }
        let depth = width(&close);
        // The nearest line above at the `}`'s depth opens its block.
        let mut rows = (row.saturating_sub(500)..row).rev().filter_map(|r| {
            let text = line(r);
            (!text.trim().is_empty()).then_some((r, text))
        });
        let (link, opener) = rows.find(|(_, l)| width(l) <= depth && !closer(l))?;
        if width(&opener) != depth || !chained(&opener) {
            return None;
        }
        for (_, l) in rows {
            if width(&l) < depth {
                return Some((link, l[..width(&l)].to_owned()));
            }
            if width(&l) == depth && !chained(&l) && !closer(&l) {
                return None;
            }
        }
        None
    }

    /// Junction: the indent of the line where the statement that `line`
    /// (on `row`) finishes started, when that is a line above.
    fn finished_statement_indent(&self, row: usize, line: &str) -> Option<String> {
        let above: Vec<String> = (row.saturating_sub(50)..row)
            .rev()
            .map(|r| self.text.slice(self.text.line_start_offset(r)..self.text.line_end_offset(r)).to_string())
            .filter(|l| !l.trim().is_empty())
            .collect();
        let bare = self.mode.language_name() == "kotlin";
        let start = &above[finished_statement_start(line, &above, bare)?];
        Some(start[..start.len() - start.trim_start_matches([' ', '\t']).len()].to_owned())
    }

    /// Junction: whether `line` (on `row`, trimmed) ends with a Kotlin
    /// binary operator whose next operand is indented from it: not inside
    /// parentheses it opens, not after another such line, and not in a
    /// condition.
    fn binary_continues(&self, row: usize, line: &str, above: Option<&str>) -> bool {
        let mut open = bracket_balance(line);
        if open > 0 || !ends_with_binary(line) || above.is_some_and(ends_with_binary) {
            return false;
        }
        for r in (row.saturating_sub(50)..row).rev() {
            let above = self.text.slice(self.text.line_start_offset(r)..self.text.line_end_offset(r)).to_string();
            open += bracket_balance(&above);
            if open > 0 {
                return !(above.contains("if (") || above.contains("while ("));
            }
        }
        true
    }

    /// Append one indent level, a tab or `tab_size` spaces.
    fn push_indent_unit(&self, indent: &mut String) {
        let tab = self.mode.tab_size();
        if tab.hard_tabs {
            indent.push('\t');
        } else {
            indent.extend(std::iter::repeat_n(' ', tab.tab_size));
        }
    }

    pub(super) fn indent_of_next_line_at(&mut self, offset: usize) -> String {
        if self.is_single_line() {
            return "".into();
        }

        let mut current_indent = String::new();
        let mut next_indent = String::new();
        let line_end_affinity = self.line_end_affinity_at(offset);
        let current_line_start_pos = self.start_of_line_at(offset, line_end_affinity);
        let next_line_start_pos = self.end_of_line_at(offset, line_end_affinity);
        for c in self.text.slice(current_line_start_pos..).chars() {
            if !c.is_whitespace() {
                break;
            }
            if c == '\n' || c == '\r' {
                break;
            }
            current_indent.push(c);
        }

        for c in self.text.slice(next_line_start_pos..).chars() {
            if !c.is_whitespace() {
                break;
            }
            if c == '\n' || c == '\r' {
                break;
            }
            next_indent.push(c);
        }

        if next_indent.len() > current_indent.len() {
            return next_indent;
        }

        // Junction: Enter on a blank line indents the new one where it
        // belongs (IntelliJ's EnterHandler asks the formatter), not at the
        // blank line's empty indent: a member's place between two members.
        if self.mode.is_smart_indent()
            && self.text.slice(current_line_start_pos..next_line_start_pos).chars().all(char::is_whitespace)
            && M::editing_syntax_context(self, offset) == crate::input::SyntaxContext::Code
        {
            let row = self.text.offset_to_point(current_line_start_pos).row;
            if let Some(indent) = self.proper_indent(row, "") {
                return indent;
            }
        }

        // Smart indent: one extra level after lines ending with a trigger.
        // Skipped inside strings and comments: the trigger is literal text.
        if let Some(rules) = self.mode.language_config() {
            if self.mode.is_smart_indent()
                && M::editing_syntax_context(self, offset) == crate::input::SyntaxContext::Code
            {
                let line_before: String = self
                    .text
                    .slice(current_line_start_pos..offset)
                    .chars()
                    .collect();
                // Junction: a start tag whose attributes span lines.
                if let Some(indent) = self.markup_enter_indent(&rules, offset) {
                    return indent;
                }
                // Junction: a statement going on, as IntelliJ's formatter.
                if let Some(continuation) = &self.code_continuation {
                    let line_after = self.text.slice(offset..next_line_start_pos).to_string();
                    let row = self.text.offset_to_point(current_line_start_pos).row;
                    let above = (0..row).rev().map(|r| self.text.slice(self.text.line_start_offset(r)..self.text.line_end_offset(r)).to_string()).find(|l| !l.trim().is_empty());
                    // A declaration's next parameter: lined up with the first
                    // (ALIGN_MULTILINE_PARAMETERS), else a level in; a call's
                    // next argument lined up too with Java's
                    // ALIGN_MULTILINE_PARAMETERS_IN_CALLS.
                    if line_after.trim().is_empty() && !above.as_deref().is_some_and(|a| goes_on(a.trim(), true)) {
                        if let Some((column, declaration)) = parameter_column(line_before.trim_end(), self.align_arguments) {
                            let record = line_before.split('(').next().is_some_and(|head| head.split_whitespace().any(|w| w == "record"));
                            if !declaration || self.align_parameters[usize::from(record)] {
                                let leading = &line_before[..line_before.len() - line_before.trim_start_matches([' ', '\t']).len()];
                                let width = line_before[leading.len()..column].chars().count();
                                return format!("{leading}{}", " ".repeat(width));
                            }
                            match &self.parameter_indent {
                                Some(indent) => current_indent.push_str(indent),
                                None => self.push_indent_unit(&mut current_indent),
                            }
                            return current_indent;
                        }
                    }
                    // A control statement split before its body: the body a
                    // level in, a condition a continuation in (IntelliJ's
                    // formatter for an unbraced body / a wrapped condition).
                    if !line_after.trim().is_empty() && matches!(self.mode.language_name().as_ref(), "kotlin" | "java") {
                        let after = line_after.trim_start();
                        match control_header_before(line_before.trim_end()) {
                            Some(ControlHeader::Keyword) if after.starts_with('(') => {
                                current_indent.push_str(continuation);
                                return current_indent;
                            }
                            Some(ControlHeader::Complete) if !after.starts_with(['{', '/']) => {
                                self.push_indent_unit(&mut current_indent);
                                return current_indent;
                            }
                            _ => {}
                        }
                    }
                    // Junction: Kotlin's binary expressions continue
                    // twice (Reformat Code's indent), except an `if` or
                    // `while` condition's operands.
                    if line_after.trim().is_empty() && self.mode.language_name() == "kotlin" && self.binary_continues(row, line_before.trim(), above.as_deref().map(str::trim)) {
                        current_indent.push_str(continuation);
                        current_indent.push_str(continuation);
                        return current_indent;
                    }
                    if line_after.trim().is_empty() && continues_statement(line_before.trim(), above.as_deref().map(str::trim)) {
                        current_indent.push_str(continuation);
                        return current_indent;
                    }
                    // A statement finished on a continuation line: back to
                    // where it started (a level in after its `{`).
                    if line_after.trim().is_empty() {
                        // After the `}` of a call chain's lambda: a new
                        // statement, back where the chain started.
                        if let Some((_, indent)) = self.closed_chain_link(row) {
                            return indent;
                        }
                        if let Some(mut indent) = self.finished_statement_indent(row, line_before.trim()) {
                            if opens_block(&line_before) {
                                self.push_indent_unit(&mut indent);
                            }
                            return indent;
                        }
                    }
                }
                if rules.opens_indent(line_before.trim_end())
                    || self.java_switch_label(&line_before)
                    || self.mode.language_name() == "kotlin" && opens_block(&line_before)
                {
                    let tab = self.mode.tab_size();
                    if tab.hard_tabs {
                        current_indent.push('\t');
                    } else {
                        for _ in 0..tab.tab_size {
                            current_indent.push(' ');
                        }
                    }
                } else {
                    let line_after = self.text.slice(offset..next_line_start_pos).to_string();
                    if rules.closes_indent(&line_after) {
                        let tab = self.mode.tab_size();
                        if current_indent.ends_with('\t') {
                            current_indent.pop();
                        } else {
                            for _ in 0..tab.tab_size {
                                if !current_indent.ends_with(' ') {
                                    break;
                                }
                                current_indent.pop();
                            }
                        }
                    }
                }
            }
        }

        current_indent
    }

    /// Delete every selection as one batch. Collapsed cursors are first
    /// expanded to a deletion range by `collapsed_target` and non-empty
    /// selections delete their own range.
    ///
    /// `collapsed_intent` is the intent to record when every cursor is
    /// collapsed, which is what makes a run of single-character deletes undo
    /// as one gesture. Deleting a real selection is always atomic.
    fn delete_selections(
        &mut self,
        silent: bool,
        collapsed_intent: EditIntent,
        mut collapsed_target: impl FnMut(&mut Self, usize) -> Range<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.is_editable() {
            self.reject_readonly_edit(cx);
            return;
        }
        let cursors: Vec<CursorSelection> = self.selections.iter().copied().collect();
        let intent = if cursors.iter().all(|sel| sel.is_empty()) {
            collapsed_intent
        } else {
            EditIntent::Atomic
        };
        let mut new_selections: Vec<CursorSelection> = Vec::with_capacity(cursors.len());
        for sel in &cursors {
            let range = if sel.is_empty() {
                collapsed_target(self, sel.cursor_offset())
            } else {
                sel.start..sel.end
            };
            let (start, end) = (range.start.min(range.end), range.start.max(range.end));
            let mut selection = *sel;
            selection.start = start;
            selection.end = end;
            new_selections.push(selection);
        }
        // Capture the user's selections before expanding or merging deletion
        // ranges. The edit ranges cannot reconstruct their original carets.
        self.undo_manager.begin_transaction_with(intent);
        self.undo_manager
            .record_selections(cursors.clone(), cursors.clone());
        self.selections.replace_all(new_selections);
        self.undo_manager.set_pending_intent(intent);

        let was_silent = self.silent_replace_text;
        self.silent_replace_text = silent;
        self.replace_text_in_range(None, "", window, cx);
        self.silent_replace_text = was_silent;
        self.undo_manager
            .record_selections(cursors, self.selections.iter().copied().collect());
        self.undo_manager.commit_transaction();
        self.pause_blink_cursor(cx);
    }

    /// Junction: sets what typed characters may become (see [`TypedEdit`]).
    pub fn set_typed_hook(&mut self, hook: Option<TypedHook>) {
        self.typed_hook = hook;
    }

    /// Junction: sets the names edited together (see [`LinkedNames`]).
    pub fn set_linked_names(&mut self, linked: Option<LinkedNames>) {
        self.linked_names = linked;
        self.linked_ranges.clear();
    }

    /// Junction: the edits that keep each linked name the same as the one
    /// an edit changes, as IntelliJ's XmlTagNameSynchronizer, which links
    /// a name at every caret: one edit per caret (or selection), each
    /// inserting name characters only. Every edit to apply (`edits` and the
    /// linked names'), where each caret goes, and the linked ranges after;
    /// `None` when no edit is within a linked name.
    fn linked_name_edits(&mut self, edits: &[(Range<usize>, String)]) -> Option<LinkedEdits> {
        let kept = std::mem::take(&mut self.linked_ranges);
        let linked = self.linked_names.clone()?;
        // Undo and redo replay what was recorded, linked names included.
        if self.replaying_history
            || self.undo_manager.is_ignoring()
            || self.ime_marked_range.is_some()
            || edits.is_empty()
            || edits.len() != self.selections.len()
            || !edits.iter().all(|(_, new_text)| new_text.chars().all(linked.is_name_char))
        {
            return None;
        }
        // Each edit's caret: a lone caret's own, else the one whose
        // selection the edit replaces.
        let carets: Vec<(CursorId, usize)> = if self.selections.is_single() {
            vec![(self.active_selection().id, self.cursor())]
        } else {
            let mut carets = Vec::with_capacity(edits.len());
            for (range, _) in edits {
                let sel = self.selections.iter().find(|sel| sel.start == range.start && sel.end == range.end)?;
                carets.push((sel.id, sel.cursor_offset()));
            }
            carets
        };
        let len = self.text.len();
        let same = |(leader, support): &(Range<usize>, Range<usize>)| {
            leader.end <= len && support.end <= len && self.text.slice(leader.clone()).to_string() == self.text.slice(support.clone()).to_string()
        };
        // Each edit's linked pair, when it has one.
        let mut pairs: Vec<Option<(Range<usize>, Range<usize>)>> = Vec::with_capacity(edits.len());
        for ((range, _), &(_, caret)) in edits.iter().zip(&carets) {
            let fits = |leader: &Range<usize>| leader.start <= range.start && range.end <= leader.end;
            let pair = match kept.iter().find(|ranges| fits(&ranges.0) && same(ranges)) {
                Some(ranges) => Some(ranges.clone()),
                None => (linked.find)(&self.text, caret)
                    .filter(|found| fits(&found.0) && same(found) && !(found.0.start < found.1.end && found.1.start < found.0.end)),
            };
            pairs.push(pair);
        }
        // A linked name another caret edits too is left to that caret.
        let taken: Vec<bool> = pairs
            .iter()
            .enumerate()
            .map(|(i, pair)| {
                let Some((_, support)) = pair else { return false };
                let meets = |s: &Range<usize>| s.start <= support.end && support.start <= s.end;
                edits.iter().any(|(range, _)| support.start <= range.start && range.end <= support.end)
                    || pairs.iter().enumerate().any(|(j, other)| j != i && other.as_ref().is_some_and(|(_, s)| meets(s)))
            })
            .collect();
        for (pair, taken) in pairs.iter_mut().zip(taken) {
            if taken {
                *pair = None;
            }
        }
        if pairs.iter().all(Option::is_none) {
            return None;
        }
        // Every edit: the typed ones, then the linked names'.
        let mut all: Vec<(Range<usize>, String)> = edits.to_vec();
        let mut support_of: Vec<Option<usize>> = vec![None; edits.len()];
        let mut names: Vec<Option<String>> = vec![None; edits.len()];
        for (i, ((range, new_text), pair)) in edits.iter().zip(&pairs).enumerate() {
            let Some((leader, support)) = pair else { continue };
            let name = self.text.slice(leader.clone()).to_string();
            let new_name = format!("{}{new_text}{}", &name[..range.start - leader.start], &name[range.end - leader.start..]);
            // Only what changes, so typing a word coalesces into one undo.
            let at = support.start + (range.start - leader.start);
            support_of[i] = Some(all.len());
            all.push((at..at + range.len(), new_text.clone()));
            names[i] = Some(new_name);
        }
        let mut ordered: Vec<&Range<usize>> = all.iter().map(|(range, _)| range).collect();
        ordered.sort_by_key(|range| (range.start, range.end));
        if ordered.windows(2).any(|w| w[0].end > w[1].start || w[0] == w[1]) {
            return None;
        }
        // Where `at` moves to, by the edits before it other than `skip`.
        let shifted = |at: usize, skip: usize| {
            let delta: isize = all
                .iter()
                .enumerate()
                .filter(|&(k, (range, _))| k != skip && range.end <= at)
                .map(|(_, (range, text))| text.len() as isize - range.len() as isize)
                .sum();
            (at as isize + delta) as usize
        };
        let mut after_carets = Vec::with_capacity(edits.len());
        let mut after = Vec::new();
        for (i, (range, new_text)) in edits.iter().enumerate() {
            after_carets.push((carets[i].0, shifted(range.start, i) + new_text.len()));
            if let (Some((leader, support)), Some(s), Some(new_name)) = (&pairs[i], support_of[i], &names[i]) {
                let leader_at = shifted(leader.start, i);
                let support_at = shifted(support.start, s);
                after.push((leader_at..leader_at + new_name.len(), support_at..support_at + new_name.len()));
            }
        }
        Some(LinkedEdits { edits: all, carets: after_carets, after })
    }

    /// Junction: Smart Keys' "Insert paired brackets" and "Insert pair
    /// quote" (a pair whose opener is its closer is a quote).
    pub fn set_auto_pairs(&mut self, brackets: bool, quotes: bool) {
        self.pair_brackets = brackets;
        self.pair_quotes = quotes;
    }

    /// Junction: Smart Keys' "Home moves caret to first non-whitespace
    /// character".
    pub fn set_smart_home(&mut self, smart_home: bool) {
        self.smart_home = smart_home;
    }

    /// Junction: Smart Keys' "Surround selection on typing quote or brace".
    pub fn set_surround_selection(&mut self, surround: bool) {
        self.surround_selection = surround;
    }

    /// Junction: Smart Keys' "Jump outside closing bracket/quote with Tab
    /// when typing".
    pub fn set_tab_out(&mut self, tab_out: bool) {
        self.tab_out = tab_out;
    }

    /// Junction: Smart Keys' "Unindent on Backspace".
    pub fn set_smart_backspace(&mut self, mode: SmartBackspace) {
        self.smart_backspace = mode;
    }

    /// Junction: Smart Keys' "Insert pair '}'".
    pub fn set_insert_pair_brace(&mut self, on: bool) {
        self.insert_pair_brace = on;
    }

    /// Junction: Enter right after a `{` that nothing closes adds the `}`
    /// below, as IntelliJ's `EnterAfterUnmatchedBraceHandler` does. The rest
    /// of the line (with the lines of a bracket opened on it) moves into the
    /// new block. Returns the range to replace, its replacement and where the
    /// caret goes.
    fn brace_on_enter(&self) -> Option<(Range<usize>, String, usize)> {
        if !self.insert_pair_brace
            || !self.is_code_editor()
            || self.column_mode
            || !self.selections.is_single()
            || !self.active_selection().is_empty()
        {
            return None;
        }
        let rules = self.mode.language_config()?;
        if !rules.brackets.iter().any(|p| p.open.as_ref() == "{" && p.close.as_ref() == "}") {
            return None;
        }
        let caret = self.cursor();
        let row = self.text.offset_to_point(caret).row;
        let line_start = self.text.line_start_offset(row);
        let line_end = self.text.line_end_offset(row);
        let before = self.text.slice(line_start..caret).to_string();
        // Kotlin also after `{ ` (KotlinEnterAfterUnmatchedBraceHandler).
        let head = if self.mode.language_name() == "kotlin" {
            before.trim_end_matches([' ', '\t'])
        } else {
            before.as_str()
        };
        if !head.ends_with('{') {
            return None;
        }
        let start = line_start + head.len();
        let unmatched = self.unmatched_braces_before(start - 1)?;
        if unmatched == 0 {
            return None;
        }
        // `{{` gets `}}` (IntelliJ's generateStringToInsert).
        let closers = head
            .chars()
            .rev()
            .take_while(|c| matches!(c, '{' | ' ' | '\t'))
            .filter(|&c| c == '{')
            .count()
            .clamp(1, unmatched);
        let rest = self.text.slice(start..line_end).to_string();
        let lead = rest.len() - rest.trim_start_matches([' ', '\t']).len();
        // Where the `}` goes: before a closer or separator right after the
        // caret, else after what starts there, which IntelliJ takes from the
        // PSI and here runs to the end of the line, or past it while a
        // bracket opened on the line stays open.
        let mut end = start + lead;
        if rest[lead..].chars().next().is_some_and(|c| !")];,%<?".contains(c)) {
            let mut stops = Vec::new();
            let mut at = end;
            for c in self.text.slice(end..).chars() {
                if matches!(c, '(' | '[' | '{' | ')' | ']' | '}' | '\n' | '\r') {
                    stops.push((at, c));
                    if matches!(c, '\n' | '\r') && stops.len() > 4096 {
                        break;
                    }
                }
                at += c.len_utf8();
            }
            end = at;
            let offsets: Vec<usize> = stops.iter().map(|&(at, _)| at).collect();
            let contexts = self.mode.syntax_contexts_at(&self.text, &offsets);
            let mut depth = 0usize;
            for (&(at, c), context) in stops.iter().zip(contexts) {
                let code = context == crate::input::SyntaxContext::Code;
                match c {
                    '\n' | '\r' if depth == 0 => {
                        end = at;
                        break;
                    }
                    '(' | '[' | '{' if code => depth += 1,
                    ')' | ']' | '}' if code => {
                        if depth == 0 {
                            end = at;
                            break;
                        }
                        depth -= 1;
                    }
                    _ => {}
                }
            }
        }
        let moved = self.text.slice(start + lead..end).to_string();
        let moved = moved.trim_end_matches([' ', '\t']);
        let line = self.text.slice(line_start..line_end).to_string();
        let own = &line[..line.len() - line.trim_start_matches([' ', '\t']).len()];
        // Junction: a `{` ending a header that spans lines (`void g(int a,`
        // / `int b) {`) opens its block at the header's first line.
        let started = self.code_continuation.as_ref().and_then(|_| self.finished_statement_indent(row, before.trim()));
        let indent = started.as_deref().unwrap_or(own);
        let tab = self.mode.tab_size();
        let level = if tab.hard_tabs { "\t".to_owned() } else { " ".repeat(tab.tab_size.max(1)) };
        let smart = self.mode.is_smart_indent();
        let inner = if smart { format!("{indent}{level}") } else { indent.to_owned() };
        // The moved lines below the first go a level deeper with the block.
        let moved = moved
            .split('\n')
            .enumerate()
            .map(|(i, l)| if i == 0 || !smart || l.trim().is_empty() { l.to_owned() } else { format!("{level}{l}") })
            .collect::<Vec<_>>()
            .join("\n");
        let replacement = format!("\n{inner}{moved}\n{indent}{}", "}".repeat(closers));
        Some((start..end, replacement, start + 1 + inner.len()))
    }

    /// Junction: around `off`, the spaces of a Kotlin lambda's `{ | }` or
    /// `{ x -> |}` that Enter splits like `{|}`: the range they take, or
    /// `None` when `off` isn't in one (or right between `{` and `}`).
    fn kotlin_lambda_gap(&self, off: usize) -> Option<(usize, usize)> {
        if self.mode.language_name() != "kotlin" {
            return None;
        }
        let row = self.text.offset_to_point(off).row;
        let line_start = self.text.line_start_offset(row);
        let line_end = self.text.line_end_offset(row);
        let before = self.text.slice(line_start..off).to_string();
        let after = self.text.slice(off..line_end).to_string();
        let head = before.trim_end_matches([' ', '\t']);
        let tail = after.trim_start_matches([' ', '\t']);
        let arrow = head.ends_with("->") && head.contains('{');
        if !tail.starts_with('}') || !(head.ends_with('{') || arrow) {
            return None;
        }
        let (start, end) = (line_start + head.len(), off + after.len() - tail.len());
        (start != end || arrow).then_some((start, end))
    }

    /// Junction: right after the `*/` ending a block or doc comment's last
    /// line (` */|`, ` * */|void m()`), the new line takes the indent of the
    /// comment's first line, not the one-space-deeper ` *` column.
    fn indent_after_comment_end(&self) -> Option<String> {
        if !self.selections.is_single() || !self.active_selection().is_empty() {
            return None;
        }
        let language = self.mode.language_name();
        if !matches!(
            language.as_ref(),
            "java" | "kotlin" | "groovy" | "c" | "cpp" | "javascript" | "typescript" | "go" | "swift" | "dart" | "scala"
        ) {
            return None;
        }
        let caret = self.cursor();
        let row = self.text.offset_to_point(caret).row;
        let before = self.text.slice(self.text.line_start_offset(row)..caret).to_string();
        let head = before.trim_end();
        if !head.ends_with("*/") || !head.trim_start().starts_with('*') {
            return None;
        }
        (row.saturating_sub(500)..row).rev().find_map(|r| {
            let text = self.text.slice(self.text.line_start_offset(r)..self.text.line_end_offset(r)).to_string();
            text.contains("/*").then(|| text.chars().take_while(|c| matches!(c, ' ' | '\t')).collect())
        })
    }

    /// Junction: the spaces and tabs right after an empty selection's caret
    /// in code, which Enter drops instead of moving them to the new line.
    fn spaces_after_caret_in_code(&self) -> Option<Range<usize>> {
        if !self.is_code_editor() || !self.selections.is_single() || !self.active_selection().is_empty() {
            return None;
        }
        let caret = self.cursor();
        let row = self.text.offset_to_point(caret).row;
        let line_end = self.text.line_end_offset(row);
        let after = self.text.slice(caret..line_end).to_string();
        let spaces = after.len() - after.trim_start_matches([' ', '\t']).len();
        (spaces > 0 && M::editing_syntax_context(self, caret) == crate::input::SyntaxContext::Code)
            .then(|| caret..caret + spaces)
    }

    /// Junction: Enter inside a string literal splits it into `"foo" +` and
    /// `"bar"` on the next line, as IntelliJ's `EnterInStringLiteralHandler`
    /// (Java) and `KotlinEnterHandler.preprocessEnterInStringLiteral` do; a
    /// string followed by `.` gets parentheses around the concatenation.
    /// Returns the range to replace, its replacement and where the caret goes.
    fn string_on_enter(&self) -> Option<(Range<usize>, String, usize)> {
        if !self.is_code_editor()
            || self.column_mode
            || !self.selections.is_single()
            || !self.active_selection().is_empty()
        {
            return None;
        }
        let language = self.mode.language_name();
        let kotlin = language == "kotlin";
        if !kotlin && language != "java" {
            return None;
        }
        let caret = self.cursor();
        use crate::input::SyntaxContext;
        if M::editing_syntax_context(self, caret) != SyntaxContext::String {
            return None;
        }
        let row = self.text.offset_to_point(caret).row;
        let line_start = self.text.line_start_offset(row);
        let line_end = self.text.line_end_offset(row);
        // A line that starts inside a raw string or text block.
        if line_start < caret && M::editing_syntax_context(self, line_start) == SyntaxContext::String {
            return None;
        }
        let line = self.text.slice(line_start..line_end).to_string();
        let (start, end, split) = string_split_at(&line, caret - line_start, kotlin)?;
        let indent: String = line.chars().take_while(|c| matches!(c, ' ' | '\t')).collect();
        // The next line goes a continuation deeper, unless this line already
        // goes on from a `+` above.
        let above = (row > 0).then(|| {
            self.text.slice(self.text.line_start_offset(row - 1)..self.text.line_end_offset(row - 1)).to_string()
        });
        let continued = above.is_some_and(|above| above.trim_end().ends_with('+'));
        let indent = if continued {
            indent
        } else {
            let tab = self.mode.tab_size();
            let unit = if tab.hard_tabs { "\t".to_owned() } else { " ".repeat(tab.tab_size.max(1)) };
            format!("{indent}{}", self.code_continuation.clone().unwrap_or(unit))
        };
        let quote = &line[start..start + 1];
        let head = format!("{}{quote} +\n{indent}{quote}", &line[start..split]);
        let tail = &line[split..end];
        let parens = line[end..].starts_with('.');
        let (open, close) = if parens { ("(", ")") } else { ("", "") };
        let replacement = format!("{open}{head}{tail}{close}");
        let caret_at = line_start + start + open.len() + head.len();
        Some((line_start + start..line_start + end, replacement, caret_at))
    }

    /// Junction: Enter inside a comment continues it, as IntelliJ's
    /// `EnterInLineCommentHandler` and `EnterHandler` (block and doc comments)
    /// do: `// a|b` gives `// b` on the new line, a `*` line of a block
    /// comment gives ` * `, a plain line of one keeps its indent, and Enter
    /// after a `/**` or `/*` that nothing closes adds the comment's end.
    /// Returns the range to replace, its replacement and where the caret goes.
    fn comment_on_enter(&self) -> Option<(Range<usize>, String, usize)> {
        if !self.is_code_editor()
            || self.column_mode
            || !self.selections.is_single()
            || !self.active_selection().is_empty()
        {
            return None;
        }
        let language = self.mode.language_name();
        let kotlin = language == "kotlin";
        if !matches!(
            language.as_ref(),
            "java" | "kotlin" | "groovy" | "c" | "cpp" | "javascript" | "typescript" | "go" | "swift" | "dart" | "scala"
        ) {
            return None;
        }
        let caret = self.cursor();
        let row = self.text.offset_to_point(caret).row;
        let line_start = self.text.line_start_offset(row);
        let line_end = self.text.line_end_offset(row);
        let before = self.text.slice(line_start..caret).to_string();
        let after = self.text.slice(caret..line_end).to_string();
        let rest = after.trim_start_matches([' ', '\t']);
        let gap = after.len() - rest.len();
        let indent: String = before.chars().take_while(|c| matches!(c, ' ' | '\t')).collect();
        let context = |offset: usize| M::editing_syntax_context(self, offset);
        use crate::input::SyntaxContext;

        // The block comment the caret is in: the last `/*` before it that no
        // `*/` closes, unless a string or a line comment holds it.
        let window_start = self.text.line_start_offset(row.saturating_sub(500));
        let window = self.text.slice(window_start..caret).to_string();
        let block = window.rfind("/*").filter(|&open| !window[open + 2..].contains("*/")).map(|open| window_start + open).filter(|&open| {
            let open_row = self.text.offset_to_point(open).row;
            let head = self.text.slice(self.text.line_start_offset(open_row)..open).to_string();
            !head.contains("//") && context(open) != SyntaxContext::String
        });

        if let Some(open) = block {
            let doc = self.text.slice(open..(open + 3).min(caret)).to_string() == "/**";
            let opener_len = if doc { 3 } else { 2 };
            if caret < open + opener_len {
                return None;
            }
            let on_opener_line = open >= line_start;
            // `/**|` or `/*|` that nothing closes: the next line that isn't
            // blank doesn't go on with a `*`.
            // Code after it on the line goes below the new comment (javaDoc
            // before3).
            if on_opener_line && !rest.contains("*/") && matches!(before.trim(), "/**" | "/*") {
                let lines = self.text.lines_len();
                let mut below = None;
                for next in row + 1..lines.min(row + 200) {
                    let start = self.text.line_start_offset(next);
                    let text = self.text.slice(start..self.text.line_end_offset(next)).to_string();
                    if !text.trim().is_empty() {
                        below = Some((start, text));
                        break;
                    }
                }
                let closed = below.as_ref().is_some_and(|(_, text)| text.trim_start().starts_with('*'));
                if !closed {
                    // What the comment documents: the code after it on this
                    // line, else the next line that isn't blank.
                    let owner = if rest.is_empty() { below.as_ref().map(|&(start, _)| start) } else { Some(caret + gap) };
                    // A `/**` alone on its line takes the indent of the line
                    // it documents, as reformatting does (javaDoc before2).
                    let indent = match &below {
                        Some((_, text)) if doc && rest.is_empty() && !text.trim_start().starts_with('}') => {
                            text.chars().take_while(|c| matches!(c, ' ' | '\t')).collect()
                        }
                        _ => indent.clone(),
                    };
                    let stub = match owner {
                        Some(owner) if doc && language == "java" => {
                            let end = self.text.line_end_offset(self.text.offset_to_point(owner).row.saturating_add(30).min(lines.saturating_sub(1)));
                            java_doc_stub(&self.text.slice(owner..end.max(owner)).to_string())
                        }
                        _ => Vec::new(),
                    };
                    let tags: String = stub.iter().map(|tag| format!("\n{indent} * {tag}")).collect();
                    let mut replacement = if kotlin && !doc {
                        format!("\n{indent}\n{indent} */")
                    } else {
                        format!("\n{indent} * {tags}\n{indent} */")
                    };
                    if rest.is_empty() {
                        let opener = format!("{indent}{}", before.trim());
                        let middle = line_start + opener.len() + 1 + replacement[1..].find('\n').unwrap_or(0);
                        return Some((line_start..line_end, format!("{opener}{replacement}"), middle));
                    }
                    let middle = caret + 1 + replacement[1..].find('\n').unwrap_or(0);
                    replacement.push_str(&format!("\n{indent}"));
                    return Some((caret..caret + gap, replacement, middle));
                }
            }
            // A KDoc on one line: its `*/` goes on a line of its own, and at
            // the start of its text the text moves under a ` * `
            // (KotlinEnterHandler.prepareKDocEndOnSeparateLine).
            if kotlin && doc && on_opener_line {
                if let Some(close) = after.find("*/").map(|at| caret + at) {
                    let lead = self.text.slice(line_start..open).to_string();
                    let li: String = lead.chars().take_while(|c| matches!(c, ' ' | '\t')).collect();
                    let start = (line_start + before.trim_end_matches([' ', '\t']).len()).max(open + 3);
                    let text = self.text.slice(caret..close).to_string();
                    let head = format!("\n{li} * ");
                    let replacement = format!("{head}{}\n{li} ", text.trim());
                    return Some((start..close, replacement, start + head.len()));
                }
            }
            if context(caret) != SyntaxContext::Comment {
                return None;
            }
            let star_line = before.trim_start().starts_with('*') && !before.trim_start().starts_with("*/");
            // A ` * ` line under the opener's `*`, or under this line's `*`.
            let align = if star_line {
                Some(indent.clone())
            } else if on_opener_line && (doc || !kotlin) {
                let open_col = self.text.slice(line_start..open).to_string();
                let lead: String = open_col.chars().map(|c| if c == '\t' { '\t' } else { ' ' }).collect();
                Some(format!("{lead} "))
            } else {
                None
            };
            // Javadoc: the text after `@param name` or `@throws Type` lines up
            // with the description (JD_ALIGN_PARAM_COMMENTS and
            // JD_ALIGN_EXCEPTION_COMMENTS, on by default).
            let description = (star_line && doc && language == "java")
                .then(|| javadoc_description_column(&self.text.slice(line_start..line_end).to_string()))
                .flatten()
                .filter(|&column| caret - line_start >= column && column > indent.len() + 1);
            let replacement = match align {
                Some(align) if rest.starts_with("*/") => format!("\n{align}"),
                Some(align) => match description {
                    Some(column) => format!("\n{align}*{}", " ".repeat(column - indent.len() - 1)),
                    None => format!("\n{align}* "),
                },
                None => format!("\n{indent}"),
            };
            let end = caret + gap;
            return Some((caret..end, replacement.clone(), caret + replacement.len()));
        }

        // A line comment: the first `//` before the caret that a comment
        // starts with, with text after the caret.
        if context(caret) != SyntaxContext::Comment {
            return None;
        }
        if rest.is_empty() {
            // At the end, spaces after the caret don't go down (AtTrailingSpaces).
            return (gap > 0 && before.contains("//"))
                .then(|| (caret..caret + gap, format!("\n{indent}"), caret + 1 + indent.len()));
        }
        let starts: Vec<usize> = before.match_indices("//").map(|(i, _)| line_start + i).collect();
        // Asked inside the `//`: a caret before a comment is outside it.
        let inside: Vec<usize> = starts.iter().map(|s| s + 1).collect();
        let contexts = self.mode.syntax_contexts_at(&self.text, &inside);
        let start = starts
            .iter()
            .zip(contexts)
            .find(|(_, c)| *c == SyntaxContext::Comment)
            .map(|(&s, _)| s)?;
        if caret < start + 2 {
            return None;
        }
        let only_comment = self.text.slice(line_start..start).to_string().trim().is_empty();
        if rest.starts_with("//") {
            // Before another `//`: it goes down, with a space after it.
            let at = caret + gap;
            let space = if rest[2..].starts_with(' ') { "" } else { " " };
            let replacement = format!("\n{indent}//{space}");
            let caret_at = if only_comment { at + replacement.len() + 1 - space.len() } else { at + 1 + indent.len() };
            return Some((at..at + 2, replacement, caret_at));
        }
        if !only_comment {
            let spacing = if gap > 0 { "" } else { " " };
            let replacement = format!("\n{indent}//{spacing}");
            return Some((caret..caret, replacement, caret + 1 + indent.len()));
        }
        // This comment's own spacing after `//`, one more inside a TODO.
        let body = self.text.slice(start + 2..line_end).to_string();
        let own: String = body.chars().take_while(|c| matches!(c, ' ' | '\t')).collect();
        let mut spacing = if own.is_empty() { " ".to_owned() } else { own.clone() };
        let said = self.text.slice(start + 2..caret).to_string();
        let todo = |s: &str| {
            let s = s.trim_start().to_lowercase();
            ["todo", "fixme"].iter().any(|w| s.starts_with(w) && !s[w.len()..].starts_with(|c: char| c.is_alphanumeric() || c == '_'))
        };
        if todo(&said) {
            spacing = format!("{own} ");
        }
        let replacement = format!("\n{indent}//{spacing}");
        Some((caret..caret + gap, replacement.clone(), caret + replacement.len()))
    }

    /// How many `{` up to the one at `brace` stay open after the `}` that
    /// follow (IntelliJ's `getUnmatchedLBracesNumberBefore`); braces outside
    /// code don't count, and `None` when the one at `brace` is not code.
    fn unmatched_braces_before(&self, brace: usize) -> Option<usize> {
        let mut braces = Vec::new();
        let mut at = 0usize;
        for chunk in self.text.chunks() {
            for (i, b) in chunk.bytes().enumerate() {
                if b == b'{' || b == b'}' {
                    braces.push((at + i, b));
                }
            }
            at += chunk.len();
        }
        let offsets: Vec<usize> = braces.iter().map(|&(at, _)| at).collect();
        let contexts = self.mode.syntax_contexts_at(&self.text, &offsets);
        let (mut open, mut closed_after) = (0isize, 0isize);
        for (&(pos, b), context) in braces.iter().zip(contexts) {
            if context != crate::input::SyntaxContext::Code {
                if pos == brace {
                    return None;
                }
                continue;
            }
            match (b, pos <= brace) {
                (b'{', true) => open += 1,
                (b'{', false) => closed_after -= 1,
                (_, true) => open = (open - 1).max(0),
                _ => {
                    closed_after += 1;
                    if closed_after == open {
                        return Some(0);
                    }
                }
            }
        }
        Some((open - closed_after).max(0) as usize)
    }

    /// Junction: Smart Keys' "End on blank line moves caret to indent
    /// position".
    pub fn set_smart_end(&mut self, on: bool) {
        self.smart_end = on;
    }

    /// Junction: End on a blank line puts the caret where the line's text
    /// belongs, writing that indent in (IntelliJ's `EndHandler`): the
    /// line's whitespace and what replaces it. Not on the document's last
    /// position, in plain text, or when the file can't be edited.
    pub(super) fn end_on_blank_line(&self) -> Option<(Range<usize>, String)> {
        if !self.smart_end
            || !self.is_code_editor()
            || !self.is_editable()
            || self.column_mode
            || !self.selections.is_single()
            || !self.active_selection().is_empty()
            || self.cursor() >= self.text.len()
        {
            return None;
        }
        let row = self.text.offset_to_point(self.cursor()).row;
        let (start, end) = (self.text.line_start_offset(row), self.text.line_end_offset(row));
        if !self.text.slice(start..end).chars().all(|c| c == ' ' || c == '\t') {
            return None;
        }
        Some((start..end, self.proper_indent(row, "")?))
    }

    /// Junction: the indent the line `row` belongs at, its text after the
    /// indent being `rest` (IntelliJ asks the formatter,
    /// `CodeStyleManager.getLineIndent`). `None` without a language
    /// configuration, as IntelliJ has none for plain text.
    fn proper_indent(&self, row: usize, rest: &str) -> Option<String> {
        let rules = self.mode.language_config()?;
        let tab = self.mode.tab_size();
        let size = tab.tab_size.max(1);
        // Where the line belongs (IntelliJ asks the formatter): the line
        // above with text's indent, a level more when that line leaves a
        // bracket open, a continuation indent for a call chain's `.next()`
        // line, a level less when the line starts with a closer.
        let leading = |text: &str| text[..text.len() - text.trim_start_matches([' ', '\t']).len()].to_owned();
        let level = if tab.hard_tabs { "\t".to_owned() } else { " ".repeat(size) };
        let mut target = String::new();
        if let Some(above) = (0..row).rev().find(|&r| {
            !self.text.slice(self.text.line_start_offset(r)..self.text.line_end_offset(r)).to_string().trim().is_empty()
        }) {
            let (start, end) = (self.text.line_start_offset(above), self.text.line_end_offset(above));
            let text = self.text.slice(start..end).to_string();
            target = leading(&text);
            // Junction: after a start tag's attribute line, as Enter there.
            let markup = self.markup_enter_indent(&rules, end);
            // A call chain's `.next()` lines get a continuation indent.
            let chained = |line: &str| line.trim_start().starts_with('.') || line.trim_start().starts_with("?.");
            // Not after the `}` of an earlier link's lambda, already there.
            if chained(&rest) && !chained(&text) && self.closed_chain_link(above).is_none() {
                target.push_str(&level);
            }
            // An opener left open on it (or the language's own rule).
            let code = |at: usize| M::editing_syntax_context(self, at) == crate::input::SyntaxContext::Code;
            let mut open = 0usize;
            for (i, c) in text.char_indices() {
                match c {
                    '(' | '[' | '{' if code(start + i) => open += 1,
                    ')' | ']' | '}' if code(start + i) => open = open.saturating_sub(1),
                    _ => {}
                }
            }
            let finished = self.code_continuation.as_ref().and_then(|_| self.finished_statement_indent(above, text.trim()));
            if let Some(markup) = markup {
                target = markup;
            } else if let Some(mut start) = finished {
                if opens_block(&text) {
                    start.push_str(&level);
                }
                target = start;
            } else if open > 0
                || ((rules.opens_indent(text.trim_end()) || self.java_switch_label(&text)) && code(start + text.trim_end().len()))
            {
                target.push_str(&level);
            }
        }
        if rest.starts_with(['}', ')', ']']) || rules.closes_indent(&rest) {
            if target.ends_with('\t') {
                target.pop();
            } else {
                let spaces = target.len() - target.trim_end_matches(' ').len();
                target.truncate(target.len() - spaces.min(size));
            }
        }
        Some(target)
    }

    /// Junction: what Backspace replaces, and with what, when the lone caret
    /// is in a line's indent: IntelliJ's `SimpleIndentingBackspaceHandler`
    /// (back to the previous multiple of the indent size) and
    /// `SmartIndentingBackspaceHandler` (the whole indent to where the line
    /// belongs; already there or further left, joined to the line above).
    fn unindent_on_backspace(&self) -> Option<(Range<usize>, String)> {
        if self.smart_backspace == SmartBackspace::Off
            || !self.is_code_editor()
            || self.column_mode
            || !self.selections.is_single()
            || !self.active_selection().is_empty()
        {
            return None;
        }
        let offset = self.cursor();
        let row = self.text.offset_to_point(offset).row;
        let line_start = self.text.line_start_offset(row);
        let line_end = self.text.line_end_offset(row);
        let before = self.text.slice(line_start..offset).to_string();
        if offset == line_start || !before.chars().all(|c| c == ' ' || c == '\t') {
            return None;
        }
        let tab = self.mode.tab_size();
        let size = tab.tab_size.max(1);
        let width = |indent: &str| {
            indent.chars().fold(0, |w, c| if c == '\t' { size * (w / size + 1) } else { w + 1 })
        };
        if self.smart_backspace == SmartBackspace::Indent {
            let target = (width(&before) - 1) / size * size;
            let mut kept = 0;
            for (i, c) in before.char_indices() {
                if width(&before[..i + c.len_utf8()]) > target {
                    break;
                }
                kept = i + c.len_utf8();
            }
            let pad = " ".repeat(target - width(&before[..kept]));
            return Some((line_start + kept..offset, pad));
        }
        let after = self.text.slice(offset..line_end).to_string();
        let end = offset + after.len() - after.trim_start_matches([' ', '\t']).len();
        let rest = self.text.slice(end..line_end).to_string();
        let target = self.proper_indent(row, &rest)?;
        if width(&self.text.slice(line_start..end).to_string()) > width(&target) {
            return Some((line_start..end, target));
        }
        if row == 0 {
            return Some((0..end, String::new()));
        }
        let above_start = self.text.line_start_offset(row - 1);
        let above = self.text.slice(above_start..self.text.line_end_offset(row - 1)).to_string();
        let start = above_start + above.trim_end_matches([' ', '\t']).len();
        if start == above_start && start != 0 {
            // A blank line above goes, the line keeps its place.
            return Some((start..end, target));
        }
        // Joined: a space between words, none next to brackets or on a
        // blank line (IntelliJ asks the formatter).
        let last = above.trim_end().chars().last();
        let first = rest.chars().next();
        let tight = first.is_none()
            || last.is_some_and(|c| matches!(c, '(' | '[' | '{' | '<' | '.'))
            || first.is_some_and(|c| matches!(c, ')' | ']' | '}' | '>' | '.' | ',' | ';'));
        Some((start..end, if tight { String::new() } else { " ".to_owned() }))
    }

    /// Junction: Tab right before a closer the editor inserted with its
    /// opener steps over it, as IntelliJ's `BraceOrQuoteOutAction` does
    /// for the scopes `TabOutScopesTracker` registers on typing a pair.
    pub(super) fn tab_out_target(&self) -> Option<usize> {
        if !self.tab_out
            || !self.is_code_editor()
            || !self.selections.is_single()
            || !self.active_selection().is_empty()
        {
            return None;
        }
        self.mode.auto_closed_pairs().closer_end_at(self.cursor())
    }

    /// Junction: what typing `text` over the lone selection `range` makes
    /// it, when it surrounds the selection (IntelliJ's
    /// `SelectionQuotingTypedHandler`).
    fn surround_target(&self, range: &Range<usize>, text: &str) -> Option<String> {
        if !self.surrounds_on_typing()
            || !self.selections.is_single()
            || range.is_empty()
            || *range != self.selected_range()
        {
            return None;
        }
        surround_selection_text(&self.text.slice(range.clone()).to_string(), text)
    }

    fn surrounds_on_typing(&self) -> bool {
        self.surround_selection
            && self.is_code_editor()
            && !self.silent_replace_text
            && self.ime_marked_range.is_none()
    }

    /// Junction: typing `text` at several carets, IntelliJ runs
    /// `SelectionQuotingTypedHandler` at each: every selection it wraps
    /// stays on its text between the delimiters, the other carets type
    /// `text` as usual. `None` when it wraps none of them. Returns the
    /// edits sorted by position and the selections after them, in
    /// `self.selections` order.
    fn surround_edits_at_carets(&self, text: &str) -> Option<(Vec<(Range<usize>, String)>, Vec<CursorSelection>)> {
        if !self.surrounds_on_typing() {
            return None;
        }
        let mut sorted: Vec<CursorSelection> = self.selections.iter().copied().collect();
        sorted.sort_by_key(|sel| sel.start);
        let mut edits = Vec::with_capacity(sorted.len());
        let mut after = Vec::with_capacity(sorted.len());
        let mut wrapped = false;
        let mut delta = 0isize;
        for sel in &sorted {
            let start = (sel.start as isize + delta) as usize;
            let wrap = (!sel.is_empty())
                .then(|| surround_selection_text(&self.text.slice(sel.start..sel.end).to_string(), text))
                .flatten();
            let (replacement, mut moved) = match wrap {
                Some(wrap) => {
                    wrapped = true;
                    let close = wrap.chars().last().map_or(0, char::len_utf8);
                    let mut moved = CursorSelection::new(sel.id, start + text.len(), start + wrap.len() - close);
                    moved.reversed = sel.reversed;
                    (wrap, moved)
                }
                None => (text.to_string(), CursorSelection::new(sel.id, start + text.len(), start + text.len())),
            };
            moved.column_anchor = None;
            delta += replacement.len() as isize - sel.len() as isize;
            edits.push((sel.start..sel.end, replacement));
            after.push(moved);
        }
        if !wrapped {
            return None;
        }
        let after = self
            .selections
            .iter()
            .filter_map(|sel| after.iter().find(|moved| moved.id == sel.id).copied())
            .collect();
        Some((edits, after))
    }

    fn pairs_allowed(&self, open: &str, close: &str) -> bool {
        if open == close { self.pair_quotes } else { self.pair_brackets }
    }

    /// Junction: the app's edit for a typed character, under the same
    /// conditions as auto-closing: one interactive keystroke at a single
    /// caret without a selection.
    fn typed_edit(&self, range: &Range<usize>, text: &str) -> Option<TypedEdit> {
        let hook = self.typed_hook.as_ref()?;
        if self.silent_replace_text
            || self.ime_marked_range.is_some()
            || !self.selections.is_single()
            || !self.active_selection().is_empty()
            || !range.is_empty()
            || range.start != self.cursor()
            || text.chars().count() != 1
        {
            return None;
        }
        hook(&self.text, range.start, text)
    }

    /// Junction: the app's edits for one typed character at several
    /// collapsed carets, as IntelliJ runs its typed handlers at each caret:
    /// the edits in order and each caret's offset before and after them, or
    /// `None` when the hook changes nothing or two edits would overlap.
    fn typed_edits_at_carets(&self, text: &str) -> Option<(Vec<(Range<usize>, String)>, Vec<(usize, usize)>)> {
        let hook = self.typed_hook.as_ref()?;
        if self.silent_replace_text
            || self.ime_marked_range.is_some()
            || text.chars().count() != 1
            || self.selections.iter().any(|sel| !sel.is_empty())
        {
            return None;
        }
        let mut carets: Vec<usize> = self.selections.iter().map(|sel| sel.start).collect();
        carets.sort_unstable();
        carets.dedup();
        let mut hooked = false;
        // Each edit's range, text, and the caret's place in that text.
        let mut planned: Vec<(Range<usize>, String, usize)> = Vec::with_capacity(carets.len());
        for &caret in &carets {
            match hook(&self.text, caret, text) {
                Some(edit) => {
                    hooked = true;
                    let start = caret.saturating_sub(edit.before);
                    let end = (caret + edit.replaces).min(self.text.len());
                    let at = edit.caret.min(edit.text.len());
                    planned.push((start..end, edit.text, at));
                }
                None => planned.push((caret..caret, text.to_owned(), text.len())),
            }
        }
        if !hooked || planned.windows(2).any(|w| w[0].0.end > w[1].0.start) {
            return None;
        }
        let mut shift = 0isize;
        let mut after = Vec::with_capacity(planned.len());
        for ((range, text, at), &caret) in planned.iter().zip(&carets) {
            after.push((caret, (range.start as isize + shift) as usize + at));
            shift += text.len() as isize - range.len() as isize;
        }
        Some((planned.into_iter().map(|(range, text, _)| (range, text)).collect(), after))
    }

    /// Decide pairing against the pre-edit text, before an opening quote can
    /// change its own syntax context. Ordinary characters never query syntax.
    fn auto_close_target(&self, range: &Range<usize>, text: &str) -> Option<(usize, SharedString)> {
        if self.silent_replace_text
            || self.ime_marked_range.is_some()
            || !self.selections.is_single()
            || !self.active_selection().is_empty()
            || !range.is_empty()
            || range.start != self.cursor()
            || text.chars().count() != 1
            || !self.mode.is_auto_close()
        {
            return None;
        }
        let rules = self.mode.language_config()?;
        // Junction: IntelliJ closes a Kotlin string template's `${` with `}`.
        if text == "{"
            && self.pair_brackets
            && self.mode.language_name() == "kotlin"
            && self.text_before_matches(range.start, "$")
            && !self.is_escaped_at(range.start - 1)
            && M::editing_syntax_context(self, range.start - 1) == crate::input::SyntaxContext::String
            && (!self.text.chars_at(range.start).next().is_some_and(|c| c.is_alphanumeric() || c == '_')
                || self.kotlin_template_wraps_more_than_a_name(range.start))
        {
            return Some((1, "}".into()));
        }
        if let Some(pair) = self.kotlin_typed_pair(range.start, text) {
            return pair;
        }
        if self
            .text
            .chars_at(range.start)
            .next()
            .is_some_and(|c| !c.is_whitespace() && !rules.auto_close_before.contains(c))
        {
            return None;
        }
        for (open, close, not_in) in rules.closing_pairs().filter(|(open, close, _)| self.pairs_allowed(open, close)) {
            let Some(prefix) = open.strip_suffix(text) else {
                continue;
            };
            if !self.text_before_matches(range.start, prefix) {
                continue;
            }
            let start = range.start - prefix.len();
            if open == close
                && (self.is_escaped_at(start)
                    || self
                        .text
                        .chars_at(start)
                        .reversed()
                        .next()
                        .is_some_and(|c| c.is_alphanumeric() || c == '_'))
            {
                continue;
            }
            if not_in.contains(&M::editing_syntax_context(self, start)) {
                continue;
            }
            return Some((open.len(), close.into()));
        }
        None
    }

    fn text_before_matches(&self, offset: usize, text: &str) -> bool {
        offset >= text.len()
            && self.text.is_char_boundary(offset - text.len())
            && self.text.slice(offset - text.len()..offset) == text
    }

    fn text_after_matches(&self, offset: usize, text: &str) -> bool {
        offset + text.len() <= self.text.len()
            && self.text.is_char_boundary(offset + text.len())
            && self.text.slice(offset..offset + text.len()) == text
    }

    fn is_escaped_at(&self, offset: usize) -> bool {
        self.text
            .chars_at(offset)
            .reversed()
            .take_while(|c| *c == '\\')
            .count()
            % 2
            == 1
    }

    /// Cursor target when a typed closer should skip over an existing one.
    ///
    /// Returns `Some(offset)` when `new_text` is a single closer from the
    /// active [`LanguageConfig`](crate::input::language_config::LanguageConfig) that already follows the collapsed cursor and is
    /// not escaped. The caller then moves the cursor without editing text or
    /// history. `None` means insert normally.
    fn skip_over_target(&self, new_text: &str) -> Option<usize> {
        if !self.mode.is_auto_close() || new_text.chars().count() != 1 {
            return None;
        }
        let rules = self.mode.language_config()?;
        let cursor = self.cursor();
        // Junction: a typed `>` steps over the one closing a Kotlin or Java
        // type argument list (`List<Set<Int|>>`), as IntelliJ's
        // `TypedHandlerUtil.handleGenericGT`.
        if new_text == ">"
            && self.pair_brackets
            && self.text.chars_at(cursor).next() == Some('>')
            && matches!(self.mode.language_name().as_ref(), "kotlin" | "java")
            && M::editing_syntax_context(self, cursor) == crate::input::SyntaxContext::Code
        {
            let row = self.text.offset_to_point(cursor).row;
            let head = self.text.slice(self.text.line_start_offset(row)..cursor).to_string().replace("->", "");
            let open = head.matches('<').count() as isize - head.matches('>').count() as isize;
            if open > 0 || self.mode.auto_closed_pairs().contains_closer(cursor, 0, 1) {
                return Some(cursor + 1);
            }
        }
        for (open, close, not_in) in rules.closing_pairs().filter(|(open, close, _)| self.pairs_allowed(open, close)) {
            for (index, _) in close.char_indices() {
                if !close[index..].starts_with(new_text)
                    || !self.text_before_matches(cursor, &close[..index])
                    || !self.text_after_matches(cursor, &close[index..])
                {
                    continue;
                }
                let context = M::editing_syntax_context(self, cursor);
                let generated =
                    self.mode
                        .auto_closed_pairs()
                        .contains_closer(cursor, index, close.len());
                if !generated
                    && not_in.contains(&context)
                    && !(context == crate::input::SyntaxContext::String && open == close)
                {
                    continue;
                }
                // Junction: IntelliJ's Java and Kotlin quote handlers step over
                // a quote that closes a literal (`isClosingQuote`), not one
                // that opens the next (`|""` gets another pair).
                if open == close
                    && !generated
                    && context != crate::input::SyntaxContext::String
                    && matches!(self.mode.language_name().as_ref(), "kotlin" | "java")
                {
                    continue;
                }
                if self.is_escaped_at(cursor - index) {
                    continue;
                }
                return Some(cursor + new_text.len());
            }
        }
        None
    }

    /// Junction: what Backspace at a lone caret deletes in Kotlin beyond the
    /// character before it, after IntelliJ's Kotlin backspace handlers:
    /// - `"${|}"` takes both template braces;
    /// - `"""|"""` takes all six quotes;
    /// - `foo<|>`, `fun <|>` take the `>` too (also in Java);
    /// - a lambda's `foo {|` takes the spaces before `{`, and with an empty
    ///   body (`foo {| }`, `foo {|\n}`) its `}` as well, when the file's
    ///   braces balance.
    fn kotlin_backspace_range(&self) -> Option<Range<usize>> {
        if !self.is_code_editor() || !self.selections.is_single() || !self.active_selection().is_empty() {
            return None;
        }
        let language = self.mode.language_name();
        let kotlin = language == "kotlin";
        if !kotlin && language != "java" {
            return None;
        }
        let off = self.cursor();
        let mut back = self.text.chars_at(off).reversed();
        let before = back.next()?;
        let before2 = back.next();
        let after = self.text.chars_at(off).next();
        let context = |at: usize| M::editing_syntax_context(self, at);
        let code = crate::input::SyntaxContext::Code;
        if before == '<' && after == Some('>') && self.mode.is_auto_close() && self.pair_brackets {
            let row = self.text.offset_to_point(off).row;
            let head = self.text.slice(self.text.line_start_offset(row)..off - 1).to_string();
            let generic = head.ends_with(|c: char| c.is_alphanumeric() || c == '_')
                || (kotlin && (head.trim_end().ends_with(" fun") || head.trim() == "fun") && head.ends_with(' '));
            return (generic && context(off - 1) == code).then(|| off - 1..off + 1);
        }
        if !kotlin {
            return None;
        }
        if before == '{' && before2 == Some('$') && after == Some('}') && !self.is_escaped_at(off - 2) {
            return (context(off - 2) != crate::input::SyntaxContext::Comment).then(|| off - 1..off + 1);
        }
        if before == '"' && self.mode.is_auto_close() && self.pair_quotes {
            if !self.text_before_matches(off, "\"\"\"") || !self.text_after_matches(off, "\"\"\"") {
                return None;
            }
            let open = off - 3;
            let lone = self.text.chars_at(open).reversed().next() != Some('"')
                && self.text.chars_at(off + 3).next() != Some('"');
            // The opener's own offset may already count as the string.
            let outside = open == 0 || context(open - 1) == code;
            return (lone && outside).then(|| open..off + 3);
        }
        if before != '{' || context(off - 1) != code {
            return None;
        }
        let row = self.text.offset_to_point(off).row;
        let line_start = self.text.line_start_offset(row);
        let head = self.text.slice(line_start..off - 1).to_string();
        if !kotlin_brace_opens_lambda(&head) {
            return None;
        }
        let ws_start = line_start + head.trim_end_matches([' ', '\t']).len();
        let mut at = off;
        let mut next = None;
        for c in self.text.chars_at(off).take(4096) {
            if !c.is_whitespace() {
                next = Some(c);
                break;
            }
            at += c.len_utf8();
        }
        // `foo {|` at the end of the file: nothing to judge the lambda by.
        if next? == '}' && kotlin_braces_balanced(&self.text.to_string()) {
            Some(ws_start..at + 1)
        } else {
            Some(ws_start..off)
        }
    }

    /// Junction: IntelliJ's Kotlin (and Java) typed handlers for a lone
    /// typed character at `at`: `Some(Some(pair))` pairs it, `Some(None)`
    /// leaves it alone, `None` falls back to the language configuration.
    /// - `<` after a class-like name (`HashSet<`, `T<`) or `fun` gets a `>`
    ///   (`LtGtTypingUtils.shouldAutoCloseAngleBracket`; Java also after
    ///   `.`), not after `listOf` or in `a <`;
    /// - Kotlin `""` then `"` opens a raw string `"""|"""`;
    /// - Kotlin `{` after `if (…)`, `for (…)`, `while (…)`, `else` or `try`
    ///   gets no `}` when the statement it would wrap follows it.
    fn kotlin_typed_pair(&self, at: usize, text: &str) -> Option<Option<(usize, SharedString)>> {
        let language = self.mode.language_name();
        let kotlin = language == "kotlin";
        if !kotlin && language != "java" {
            return None;
        }
        let code = |at: usize| M::editing_syntax_context(self, at) == crate::input::SyntaxContext::Code;
        let is_word = |c: char| c.is_alphanumeric() || c == '_';
        let next = self.text.chars_at(at).next();
        let row = self.text.offset_to_point(at).row;
        let head = self.text.slice(self.text.line_start_offset(row)..at).to_string();
        match text {
            // A KDoc link, as `KDocTypedHandler`: `]` after any typed `[`.
            "[" if kotlin
                && self.pair_brackets
                && M::editing_syntax_context(self, at) == crate::input::SyntaxContext::Comment
                && {
                    let before = self.text.slice(0..at).to_string();
                    before.rfind("/**").is_some_and(|open| !before[open..].contains("*/"))
                } =>
            {
                Some(Some((1, "]".into())))
            }
            "<" if self.pair_brackets => {
                if next.is_some_and(is_word) || !code(at) {
                    return None;
                }
                let name = &head[head.trim_end_matches(is_word).len()..];
                let class_like = name.chars().next().is_some_and(char::is_uppercase)
                    && (name.chars().count() == 1 || name.chars().skip(1).any(char::is_lowercase));
                let after_fun = kotlin && {
                    let trimmed = head.trim_end();
                    trimmed.ends_with("fun") && !trimmed[..trimmed.len() - 3].ends_with(is_word)
                };
                let after_dot = !kotlin && head.ends_with('.');
                Some((class_like || after_fun || after_dot).then(|| (1, ">".into())))
            }
            "\"" if kotlin
                && self.pair_quotes
                && head.ends_with("\"\"")
                && !head.ends_with("\"\"\"")
                && next != Some('"')
                && !self.is_escaped_at(at - 2) =>
            {
                let open = at - 2;
                (open == 0 || code(open - 1)).then_some(Some((3, "\"\"\"".into())))
            }
            // TypedQuoteImpl.handleQuote: an opening quote is closed whatever
            // comes before it, unless an identifier character follows; in
            // Java only before the tokens JavaQuoteHandler's
            // isAppropriateElementTypeForLiteral allows.
            "\"" | "'" if self.pair_quotes => {
                if self.is_escaped_at(at) || !code(at) {
                    return None;
                }
                let mut after = self.text.chars_at(at);
                // Inside a text block the java_text_block_edit didn't open.
                if !kotlin && text == "\"" && self.java_text_block_quote(at) {
                    return Some(None);
                }
                let paired = match (after.next(), after.next()) {
                    (None, _) => true,
                    (Some(c), _) if is_word(c) => false,
                    _ if kotlin => true,
                    (Some(c), _) if c.is_whitespace() => true,
                    (Some('/'), next) => matches!(next, Some('/' | '*')),
                    (Some(c), _) => matches!(c, ';' | ',' | ')' | ']' | '}' | '"' | '\''),
                };
                // Java's hasNonClosedLiteral: some literal from the new quote
                // to the end of the line is left open.
                let paired = paired && (kotlin || {
                    let row = self.text.offset_to_point(at).row;
                    let rest = self.text.slice(at..self.text.line_end_offset(row)).to_string();
                    java_line_leaves_literal_open(&format!("{text}{rest}"))
                });
                Some(paired.then(|| (1, text.to_owned().into())))
            }
            // TypedParenImpl.afterLParenTyped closes `(` and `[` only before the
            // tokens KotlinPairMatcher / JavaBraceMatcher allow.
            "(" | "[" if self.pair_brackets => {
                if !code(at) {
                    return Some(None);
                }
                let mut after = self.text.chars_at(at);
                let paired = match (after.next(), after.next()) {
                    (None, _) => true,
                    (Some(c), _) if c.is_whitespace() => true,
                    (Some('/'), next) => matches!(next, Some('/' | '*')),
                    (Some(';' | ',' | ')' | ']' | '}' | '{'), _) => true,
                    (Some(':'), next) => kotlin && next != Some(':'),
                    // Not `...` or a literal like `.5`.
                    (Some('.'), next) => !kotlin && !next.is_some_and(|c| c == '.' || c.is_ascii_digit()),
                    _ => false,
                };
                let paired = paired && !self.typed_bracket_has_match(at, text.as_bytes()[0]);
                Some(paired.then(|| (1, if text == "(" { ")" } else { "]" }.into())))
            }
            "{" if kotlin && self.pair_brackets => self.kotlin_brace_wraps_body(at).then_some(None),
            "{" if self.pair_brackets => self.java_brace_pair(at),
            _ => None,
        }
    }

    /// Junction: a `"` typed after `""` in Java code opens a text block, as
    /// `JavaQuoteHandler.insertClosingQuote`: the closing `"""` goes on a
    /// line of its own, a continuation indent deeper than the statement,
    /// with the caret before it. The edit, its text and the caret offset in
    /// it; `None` unless the `""` opens a literal and no `"""` after it would
    /// already close the block.
    fn java_text_block_edit(&self, range: &Range<usize>, text: &str) -> Option<(Range<usize>, String, usize)> {
        if text != "\""
            || !self.pair_quotes
            || !self.mode.is_auto_close()
            || !range.is_empty()
            || range.start != self.cursor()
            || self.silent_replace_text
            || self.ime_marked_range.is_some()
            || !self.selections.is_single()
            || self.mode.language_name() != "java"
            || !self.java_text_block_quote(range.start)
        {
            return None;
        }
        let at = range.start;
        if self.text.chars_at(at).next().is_some_and(|c| c.is_alphanumeric() || c == '_') {
            return None;
        }
        let rest = self.text.slice(at..(at + 65536).min(self.text.len())).to_string();
        if rest.matches("\"\"\"").count() % 2 == 1 {
            return None;
        }
        let row = self.text.offset_to_point(at).row;
        let line = self.text.slice(self.text.line_start_offset(row)..at).to_string();
        let indent: String = line.chars().take_while(|c| matches!(c, ' ' | '\t')).collect();
        let tab = self.mode.tab_size();
        let unit = if tab.hard_tabs { "\t".to_owned() } else { " ".repeat(tab.tab_size.max(1)) };
        let continuation = self.code_continuation.clone().unwrap_or(unit);
        let head = format!("\"\n{indent}{continuation}");
        let caret = head.len();
        Some((at..at, format!("{head}\"\"\""), caret))
    }

    /// Junction: a Kotlin `{` typed after `)`, `else` or `try` right before
    /// the `}` of a lambda opened on the same line gets `} ` after it, as
    /// `KotlinTypedHandler.charTyped` does for a nested lambda
    /// (`Array(200) |}` → `Array(200) {|} }`). The edit, its text and the
    /// caret offset in it.
    fn kotlin_nested_lambda_brace(&self, range: &Range<usize>, text: &str) -> Option<(Range<usize>, String, usize)> {
        if text != "{"
            || !self.pair_brackets
            || !self.mode.is_auto_close()
            || !range.is_empty()
            || range.start != self.cursor()
            || self.silent_replace_text
            || self.ime_marked_range.is_some()
            || !self.selections.is_single()
            || self.mode.language_name() != "kotlin"
            || self.text.chars_at(range.start).next() != Some('}')
        {
            return None;
        }
        let at = range.start;
        let row = self.text.offset_to_point(at).row;
        let line_start = self.text.line_start_offset(row);
        let head = self.text.slice(line_start..at).to_string();
        let trimmed = head.trim_end();
        let is_word = |c: char| c.is_alphanumeric() || c == '_';
        let word = &trimmed[trimmed.trim_end_matches(is_word).len()..];
        if !trimmed.ends_with(')') && !matches!(word, "else" | "try") {
            return None;
        }
        // The `{` on this line that the `}` after the caret closes.
        let braces: Vec<usize> = head.match_indices(['{', '}']).map(|(i, _)| line_start + i).collect();
        let mut offsets = braces.clone();
        offsets.push(at);
        let contexts = self.mode.syntax_contexts_at(&self.text, &offsets);
        if contexts.last() != Some(&crate::input::SyntaxContext::Code) {
            return None;
        }
        let mut depth = 0usize;
        let open = braces.iter().zip(&contexts).rev().find_map(|(&b, context)| {
            if *context != crate::input::SyntaxContext::Code {
                return None;
            }
            if head.as_bytes()[b - line_start] == b'}' {
                depth += 1;
                None
            } else if depth == 0 {
                Some(b)
            } else {
                depth -= 1;
                None
            }
        })?;
        kotlin_brace_opens_lambda(&head[..open - line_start]).then(|| (at..at, "{} ".to_owned(), 1))
    }

    /// Junction: whether a `"` typed at `at` is the third of a Java text
    /// block's opening `"""`: an unescaped `""` before it starts a literal.
    fn java_text_block_quote(&self, at: usize) -> bool {
        self.text_before_matches(at, "\"\"")
            && !self.text_before_matches(at, "\"\"\"")
            && !self.is_escaped_at(at - 2)
            && M::editing_syntax_context(self, at - 2) == crate::input::SyntaxContext::Code
    }

    /// Junction: a Kotlin `{` typed at `at` after a `$` typed just before it,
    /// with a name after the caret, still gets its `}` unless the template
    /// would be just `${name}` (KotlinTypedHandler's
    /// `isSimpleLongTemplateEntry` and `isAfterTypedDollar`).
    fn kotlin_template_wraps_more_than_a_name(&self, at: usize) -> bool {
        if self.kotlin_typed_dollar != Some(at - 1) {
            return false;
        }
        let row = self.text.offset_to_point(at).row;
        let rest = self.text.slice(at..self.text.line_end_offset(row)).to_string();
        let after = rest.trim_start_matches(|c: char| c.is_alphanumeric() || c == '_');
        !after.starts_with('}')
    }

    /// Junction: whether a `(` or `[` typed at `at` would already have a
    /// match, as IntelliJ's `TypedParenImpl.afterLParenTyped` decides:
    /// from the leftmost unmatched bracket of the same kind in the run that
    /// ends with the typed one (`BraceMatchingUtil.findLeftmostLParen`),
    /// a strict forward match (`matchBrace`). Brackets in strings and
    /// comments don't count. The search stays within 8 KiB (about 200
    /// lines) either way: each bracket's context costs a tree lookup, and the
    /// whole window takes about 1.5 ms in a large Kotlin file.
    fn typed_bracket_has_match(&self, at: usize, open: u8) -> bool {
        const WINDOW: usize = 8192;
        let pair = |o: u8| match o {
            b'(' => b')',
            b'[' => b']',
            _ => b'}',
        };
        // Calls `f` with the code brackets of `range`, in the given direction,
        // until it returns false. Their contexts are asked about in batches,
        // since the deciding bracket is usually close by.
        let scan = |range: Range<usize>, forward: bool, f: &mut dyn FnMut(usize, u8) -> bool| {
            let bytes = self.text.slice(range.clone()).to_string().into_bytes();
            let mut found: Vec<usize> = (0..bytes.len())
                .filter(|&i| matches!(bytes[i], b'(' | b')' | b'[' | b']' | b'{' | b'}'))
                .collect();
            if !forward {
                found.reverse();
            }
            for batch in found.chunks(32) {
                let offsets: Vec<usize> = batch.iter().map(|&i| range.start + i).collect();
                let contexts = self.mode.syntax_contexts_at(&self.text, &offsets);
                for (&i, context) in batch.iter().zip(contexts) {
                    if context == crate::input::SyntaxContext::Code && !f(range.start + i, bytes[i]) {
                        return;
                    }
                }
            }
        };
        let char_floor = |mut i: usize| {
            while !self.text.is_char_boundary(i) {
                i -= 1;
            }
            i
        };
        let mut leftmost = at;
        let mut closers = Vec::new();
        scan(char_floor(at.saturating_sub(WINDOW))..at, false, &mut |i, c| {
            if matches!(c, b')' | b']' | b'}') {
                closers.push(c);
                true
            } else if let Some(closer) = closers.pop() {
                pair(c) == closer
            } else if c == open {
                leftmost = i;
                true
            } else {
                false
            }
        });
        // None while undecided.
        let mut stack = vec![open];
        let matched = std::cell::Cell::new(None);
        let mut step = |_: usize, c: u8| {
            if matches!(c, b'(' | b'[' | b'{') {
                stack.push(c);
                return true;
            }
            if stack.pop().is_none_or(|top| pair(top) != c) {
                matched.set(Some(false));
            } else if stack.is_empty() {
                matched.set(Some(true));
            }
            matched.get().is_none()
        };
        if leftmost < at {
            scan(leftmost + 1..at, true, &mut step);
            if matched.get().is_none() {
                step(at, open);
            }
        }
        if matched.get().is_none() {
            scan(at..char_floor((at + WINDOW).min(self.text.len())), true, &mut step);
        }
        matched.get() == Some(true)
    }

    /// Junction: whether a Kotlin `{` typed at `at` follows a control-flow
    /// header (`if (…)`, `for (…)`, `while (…)`, `else`, `try`, possibly on
    /// the line above) whose body statement already comes after it, so
    /// IntelliJ's `KotlinTypedHandler` adds no `}`.
    fn kotlin_brace_wraps_body(&self, at: usize) -> bool {
        let row = self.text.offset_to_point(at).row;
        let Some(header_row) = (row.saturating_sub(20)..=row).rev().find(|&r| {
            let end = if r == row { at } else { self.text.line_end_offset(r) };
            !self.text.slice(self.text.line_start_offset(r)..end).to_string().trim().is_empty()
        }) else {
            return false;
        };
        let end = if header_row == row { at } else { self.text.line_end_offset(header_row) };
        let head = self.text.slice(self.text.line_start_offset(header_row)..end).to_string();
        let head = head.trim_end();
        let is_word = |c: char| c.is_alphanumeric() || c == '_';
        let last_word = |s: &str| s[s.trim_end_matches(is_word).len()..].to_owned();
        let header = if head.ends_with(')') {
            let mut depth = 0;
            head.char_indices().rev().find_map(|(i, c)| {
                match c {
                    ')' => depth += 1,
                    '(' => {
                        depth -= 1;
                        if depth == 0 {
                            return Some(i);
                        }
                    }
                    _ => {}
                }
                None
            })
            .is_some_and(|open| matches!(last_word(head[..open].trim_end()).as_str(), "if" | "for" | "while"))
        } else {
            matches!(last_word(head).as_str(), "else" | "try")
        };
        if !header || M::editing_syntax_context(self, at) != crate::input::SyntaxContext::Code {
            return false;
        }
        // The first thing after the caret, past blank lines and `//` comments.
        let rest = self.text.slice(at..(at + 4096).min(self.text.len())).to_string();
        let mut body = rest.trim_start();
        while body.starts_with("//") {
            body = body.find('\n').map_or("", |n| body[n..].trim_start());
        }
        !body.is_empty() && !body.starts_with(['}', ')'])
    }

    /// Junction: after `{` or `}` typed as the first thing on a line (in
    /// C-like languages), the line moves to where it belongs, as IntelliJ's
    /// `TypedHandler.indentBrace`. In Kotlin also, after
    /// `KotlinTypedHandler.autoIndentCase`: a line starting a call chain
    /// (`.`, `?.`) or going on with `?:`, `&&`, `||`, a class header's
    /// supertype list (`:`), and a property's `get(` / `set(`.
    fn reindent_typed_line(&mut self, typed: &str, window: &mut Window, cx: &mut Context<Self>) {
        if !self.is_code_editor()
            || !self.mode.is_smart_indent()
            || !self.selections.is_single()
            || !self.active_selection().is_empty()
            || !matches!(typed, "{" | "}" | "." | ":" | "&" | "|" | "(")
        {
            return;
        }
        let language = self.mode.language_name();
        let kotlin = language == "kotlin";
        let c_like = matches!(
            language.as_ref(),
            "java" | "kotlin" | "groovy" | "c" | "cpp" | "javascript" | "typescript" | "go" | "swift" | "dart" | "scala" | "rust"
        );
        if !c_like || (!kotlin && !matches!(typed, "{" | "}") && !(typed == ":" && language == "java")) {
            return;
        }
        let caret = self.cursor();
        let row = self.text.offset_to_point(caret).row;
        let start = self.text.line_start_offset(row);
        let end = self.text.line_end_offset(row);
        let before = self.text.slice(start..caret).to_string();
        let word = before.trim_start_matches([' ', '\t']);
        if M::editing_syntax_context(self, caret - typed.len()) != crate::input::SyntaxContext::Code {
            return;
        }
        let indent = &before[..before.len() - word.len()];
        let rest = self.text.slice(start + indent.len()..end).to_string();
        let target = if word == "}" {
            // The indent of the line holding the matching `{`.
            let close = caret - 1;
            let from = close.saturating_sub(65536);
            let scan = self.text.slice(from..close).to_string();
            let mut depth = 0usize;
            let open = scan.char_indices().rev().find_map(|(i, c)| {
                if !matches!(c, '{' | '}') || M::editing_syntax_context(self, from + i) != crate::input::SyntaxContext::Code {
                    return None;
                }
                if c == '}' {
                    depth += 1;
                } else if depth == 0 {
                    return Some(from + i);
                } else {
                    depth -= 1;
                }
                None
            });
            match open {
                Some(open) => {
                    let open_row = self.text.offset_to_point(open).row;
                    let line = self.text.slice(self.text.line_start_offset(open_row)..open).to_string();
                    Some(line[..line.len() - line.trim_start_matches([' ', '\t']).len()].to_owned())
                }
                None => self.proper_indent(row, &rest),
            }
        } else if word == typed && typed == "{" || matches!(word, "." | "?.") {
            self.proper_indent(row, &rest)
        } else if kotlin {
            self.kotlin_continuation_indent(row, word)
        } else if typed == ":" && self.java_switch_label(word) {
            self.java_case_indent(start)
        } else {
            None
        };
        let Some(target) = target else {
            return;
        };
        if target == indent {
            return;
        }
        let shift = target.len() as isize - indent.len() as isize;
        self.replace_text_in_ranges(&[(start..start + indent.len(), target)], window, cx);
        self.set_cursor_to((caret as isize + shift) as usize);
        self.update_preferred_column();
    }

    /// Junction: whether `line` is a Java `case …:` or `default:` label,
    /// whose statements go a level deeper (IntelliJ's
    /// `isColonAfterLabelOrCase`).
    fn java_switch_label(&self, line: &str) -> bool {
        let code = line.trim();
        self.mode.language_name() == "java"
            && code.ends_with(':')
            && !code.ends_with("::")
            && !code.contains("->")
            && (code.starts_with("case ") || code.strip_prefix("default").is_some_and(|rest| rest.trim_start() == ":"))
    }

    /// Junction: where the label of the line starting at `start` belongs, as
    /// IntelliJ re-indents it once its `:` is typed
    /// (`JavaTypedHandlerBase.autoIndentCase`): by the innermost open
    /// `switch`.
    fn java_case_indent(&self, start: usize) -> Option<String> {
        let mut from = start.saturating_sub(65536);
        while !self.text.is_char_boundary(from) {
            from += 1;
        }
        let scan = self.text.slice(from..start).to_string();
        let mut depth = 0usize;
        let open = scan.char_indices().rev().find_map(|(i, c)| {
            if !matches!(c, '{' | '}') || M::editing_syntax_context(self, from + i) != crate::input::SyntaxContext::Code {
                return None;
            }
            if c == '}' {
                depth += 1;
            } else if depth == 0 {
                return Some(i);
            } else {
                depth -= 1;
            }
            None
        })?;
        let head = scan[..open].trim_end();
        let at = head.rfind("switch")?;
        let selector = head[at + "switch".len()..].trim_start();
        if !selector.starts_with('(') || !selector.ends_with(')') {
            return None;
        }
        let line = &head[head[..at].rfind('\n').map_or(0, |i| i + 1)..at];
        let mut indent = line[..line.len() - line.trim_start_matches([' ', '\t']).len()].to_owned();
        if self.indent_case {
            self.push_indent_unit(&mut indent);
        }
        Some(indent)
    }

    /// Junction: the indent of a Kotlin line at `row` whose text before the
    /// caret is `word`, when that starts one of `KotlinTypedHandler`'s
    /// auto-indent cases: `?:`, `&&`, `||` (a continuation indent, or the
    /// line above's when it starts the same way or leaves a bracket open),
    /// `:` under a class or object header, `get(` / `set(` under a property.
    fn kotlin_continuation_indent(&self, row: usize, word: &str) -> Option<String> {
        let above = (0..row).rev().find_map(|r| {
            let text = self.text.slice(self.text.line_start_offset(r)..self.text.line_end_offset(r)).to_string();
            (!text.trim().is_empty()).then_some(text)
        })?;
        let indent = above[..above.len() - above.trim_start().len()].to_owned();
        let tab = self.mode.tab_size();
        let level = if tab.hard_tabs { "\t".to_owned() } else { " ".repeat(tab.tab_size.max(1)) };
        let deeper = |mut s: String| {
            s.push_str(&level);
            s
        };
        let code = above.trim();
        fn strip(mut s: &str) -> &str {
            const MODIFIERS: [&str; 12] =
                ["private", "protected", "internal", "public", "override", "open", "final", "inline", "external", "lateinit", "const", "abstract"];
            while let Some(r) = MODIFIERS.iter().find_map(|m| s.strip_prefix(m).filter(|r| r.starts_with(' ')).map(str::trim_start)) {
                s = r;
            }
            s
        }
        match word {
            "?:" | "&&" | "||" => {
                if ["?:", "&&", "||"].iter().any(|op| code.starts_with(op)) {
                    return Some(indent);
                }
                Some(deeper(indent))
            }
            ":" => {
                let header = strip(code.strip_prefix("data ").unwrap_or(code));
                let declares = ["class ", "object ", "interface ", "companion object", "enum class ", "sealed class ", "data class "]
                    .iter()
                    .any(|k| header.starts_with(k));
                (declares && !code.ends_with('{')).then(|| deeper(indent))
            }
            _ => {
                let accessor = |s: &str| {
                    let s = strip(s);
                    s.starts_with("get(") || s.starts_with("set(") || s == "get" || s == "set" || s.starts_with("get ") || s.starts_with("set ")
                };
                if !(word.ends_with("get(") || word.ends_with("set(")) || !accessor(word) {
                    return None;
                }
                if accessor(code) {
                    return Some(indent);
                }
                let property = strip(code);
                (property.starts_with("val ") || property.starts_with("var ")).then(|| deeper(indent))
            }
        }
    }

    /// Junction: where a typed `,` or `)` at the lone caret adds `val` to a
    /// Kotlin data, inline or value class's constructor parameter (Smart
    /// Keys' "Auto-add val keyword to data/inline class constructor
    /// parameters"), see [`kotlin_val_insert_offset`].
    fn kotlin_val_target(&self, typed: &str) -> Option<usize> {
        if !self.kotlin_data_class_val
            || !matches!(typed, "," | ")")
            || !self.is_code_editor()
            || !self.is_editable()
            || !self.selections.is_single()
            || !self.active_selection().is_empty()
            || self.mode.language_name() != "kotlin"
        {
            return None;
        }
        let caret = self.cursor();
        let mut from = caret.saturating_sub(8192);
        while !self.text.is_char_boundary(from) {
            from += 1;
        }
        if M::editing_syntax_context(self, caret) != crate::input::SyntaxContext::Code {
            return None;
        }
        kotlin_val_insert_offset(&self.text.slice(from..caret).to_string()).map(|at| from + at)
    }

    fn insert_kotlin_val(&mut self, at: usize, window: &mut Window, cx: &mut Context<Self>) {
        let caret = self.cursor();
        self.replace_text_in_ranges(&[(at..at, "val ".to_owned())], window, cx);
        self.set_cursor_to(caret + 4);
        self.update_preferred_column();
    }

    /// Junction: Smart Keys › Kotlin "Auto-add val keyword to data/inline
    /// class constructor parameters" (on by default, as in IntelliJ).
    pub fn set_kotlin_data_class_val(&mut self, on: bool) {
        self.kotlin_data_class_val = on;
    }

    /// Junction: a Java `{` typed at `at` inside a code block (a method body,
    /// a block, a switch) gets no `}`: IntelliJ's `JavaTypedHandlerBase`
    /// leaves it to Enter ("manually wrapping part of method's code in 'if',
    /// 'while', etc"). A lambda's `-> {`, an anonymous class's `new X() {`,
    /// a local class or record, an array initializer and class bodies still
    /// get theirs (`None`: the language configuration decides).
    fn java_brace_pair(&self, at: usize) -> Option<Option<(usize, SharedString)>> {
        let code = |o: usize| M::editing_syntax_context(self, o) == crate::input::SyntaxContext::Code;
        if !code(at) {
            return None;
        }
        let mut from = at.saturating_sub(65536);
        while !self.text.is_char_boundary(from) {
            from += 1;
        }
        let before = self.text.slice(from..at).to_string();
        let head = strip_c_comments(&before);
        let head = head.trim_end();
        if head.is_empty() || head.ends_with(['=', ']', ',']) {
            return None;
        }
        // The innermost `{` still open before the caret. Braces are asked
        // about in batches, nearest first, since it is usually close by.
        let braces: Vec<usize> = before.bytes().enumerate().rev().filter(|(_, c)| matches!(c, b'{' | b'}')).map(|(i, _)| i).collect();
        let mut depth = 0usize;
        let mut open = None;
        'scan: for batch in braces.chunks(32) {
            let offsets: Vec<usize> = batch.iter().map(|&i| from + i).collect();
            let contexts = self.mode.syntax_contexts_at(&self.text, &offsets);
            for (&i, context) in batch.iter().zip(contexts) {
                if context != crate::input::SyntaxContext::Code {
                    continue;
                }
                if before.as_bytes()[i] == b'}' {
                    depth += 1;
                } else if depth == 0 {
                    open = Some(i);
                    break 'scan;
                } else {
                    depth -= 1;
                }
            }
        }
        let open = open?;
        let enclosing = java_brace_header(&before[..open]);
        if enclosing.is_empty() || enclosing.ends_with(['=', ']', ',']) || java_header_opens_class_body(&enclosing) {
            return None;
        }
        if self.java_case_rule_body_end(at, at).is_some() {
            return Some(None);
        }
        let header = java_brace_header(&before);
        if header.ends_with("->") || java_header_opens_class_body(&header) {
            return None;
        }
        Some(None)
    }

    /// Junction: when the caret at `at` follows a Java switch rule's `->`
    /// (`case 1 -> |foo();`) and expression or throw statements follow it,
    /// the end of the last of them, which a typed `{` wraps
    /// (`JavaTypedHandlerBase.processOpenBraceInOneLineCaseRule`).
    fn java_case_rule_body_end(&self, at: usize, body: usize) -> Option<usize> {
        let row = self.text.offset_to_point(at).row;
        let mut label = self.text.slice(self.text.line_start_offset(row)..at).to_string();
        // Or the `case` line above (`case 1 ->` / `|foo();`).
        if label.trim().is_empty() {
            label = (row.saturating_sub(5)..row).rev().find_map(|r| {
                let text = self.text.slice(self.text.line_start_offset(r)..self.text.line_end_offset(r)).to_string();
                (!text.trim().is_empty()).then_some(text)
            })?;
        }
        let label = label.trim();
        if !label.ends_with("->") || !(label.starts_with("case ") || label.starts_with("default")) {
            return None;
        }
        let rest = self.text.slice(body..(body + 65536).min(self.text.len())).to_string();
        let mut end = None;
        let mut i = rest.len() - rest.trim_start().len();
        let starts_rule_end = |s: &str| {
            let word = s.split(|c: char| !c.is_alphanumeric() && c != '_').next().unwrap_or("");
            s.is_empty()
                || s.starts_with(['}', '{'])
                || matches!(word, "case" | "default" | "if" | "for" | "while" | "do" | "try" | "switch" | "synchronized" | "return" | "break" | "yield" | "continue")
        };
        if starts_rule_end(&rest[i..]) {
            return None;
        }
        let b = rest.as_bytes();
        let mut depth = 0i32;
        while i < b.len() {
            if rest[i..].starts_with("//") {
                i += rest[i..].find('\n').unwrap_or(b.len() - i);
                continue;
            }
            if rest[i..].starts_with("/*") {
                i += rest[i + 2..].find("*/").map_or(b.len() - i, |n| n + 4);
                continue;
            }
            match b[i] {
                q @ (b'"' | b'\'') => {
                    i += 1;
                    while i < b.len() && b[i] != q && b[i] != b'\n' {
                        i += if b[i] == b'\\' { 2 } else { 1 };
                    }
                }
                b'(' | b'[' | b'{' => depth += 1,
                b')' | b']' | b'}' => {
                    depth -= 1;
                    if depth < 0 {
                        return end;
                    }
                }
                b';' if depth == 0 => {
                    end = Some(body + i + 1);
                    if starts_rule_end(skip_c_comments(&rest[i + 1..])) {
                        return end;
                    }
                }
                _ => {}
            }
            i += 1;
        }
        end
    }

    /// Junction: after a `{` typed at a Java switch rule's `->` with
    /// statements after it, the `}` after them on a line of its own at the
    /// `case` line's indent, and the statement moved off the `case` line.
    fn wrap_java_case_rule(&mut self, typed: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if typed != "{"
            || !self.pair_brackets
            || self.mode.language_name() != "java"
            || !self.is_code_editor()
            || !self.selections.is_single()
            || !self.active_selection().is_empty()
        {
            return false;
        }
        let caret = self.cursor();
        if caret == 0 || self.text.chars_at(caret).reversed().next() != Some('{') {
            return false;
        }
        let Some(end) = self.java_case_rule_body_end(caret - 1, caret) else {
            return false;
        };
        let row = self.text.offset_to_point(caret).row;
        let line = self.text.slice(self.text.line_start_offset(row)..caret).to_string();
        let indent: String = line.chars().take_while(|c| matches!(c, ' ' | '\t')).collect();
        let tab = self.mode.tab_size();
        let level = if tab.hard_tabs { "\t".to_owned() } else { " ".repeat(tab.tab_size.max(1)) };
        let rest = self.text.slice(caret..self.text.line_end_offset(row)).to_string();
        // One edit at a time: several ranges would leave a caret at each.
        self.replace_text_in_ranges(&[(end..end, format!("\n{indent}}}"))], window, cx);
        if !rest.trim().is_empty() {
            let spaces = rest.len() - rest.trim_start().len();
            self.replace_text_in_ranges(&[(caret..caret + spaces, format!("\n{indent}{level}"))], window, cx);
        }
        self.set_cursor_to(caret);
        self.update_preferred_column();
        true
    }

    /// Junction: a Java `{` typed just before the `)` closing an `if` or
    /// `while` condition with nothing after it (`if (f()|)`) completes the
    /// statement with a block, as IntelliJ's `JavaTypedHandlerBase` runs
    /// Complete Current Statement there (testFixIfByBrace,
    /// testFixWhileByBrace). Returns the range to replace, its text and the
    /// caret's place in it.
    fn java_brace_completes_statement(&self, range: &Range<usize>, text: &str) -> Option<(Range<usize>, String, usize)> {
        if text != "{"
            || !self.pair_brackets
            || !range.is_empty()
            || range.start != self.cursor()
            || self.silent_replace_text
            || self.ime_marked_range.is_some()
            || !self.is_code_editor()
            || !self.selections.is_single()
            || self.mode.language_name() != "java"
        {
            return None;
        }
        let caret = range.start;
        let row = self.text.offset_to_point(caret).row;
        let line_start = self.text.line_start_offset(row);
        let line_end = self.text.line_end_offset(row);
        let after = self.text.slice(caret..line_end).to_string();
        if !after.starts_with(')') || !after[1..].trim().is_empty() {
            return None;
        }
        let code = |o: usize| M::editing_syntax_context(self, o) == crate::input::SyntaxContext::Code;
        if !code(caret) {
            return None;
        }
        let before = self.text.slice(line_start..caret).to_string();
        let mut depth = 0;
        let open = before.char_indices().rev().find_map(|(i, c)| {
            match c {
                ')' if code(line_start + i) => depth += 1,
                '(' if code(line_start + i) => {
                    if depth == 0 {
                        return Some(i);
                    }
                    depth -= 1;
                }
                _ => {}
            }
            None
        })?;
        let keyword = before[..open].trim_end();
        let word = &keyword[keyword.trim_end_matches(|c: char| c.is_alphanumeric() || c == '_').len()..];
        let condition = before[open + 1..].trim();
        if !matches!(word, "if" | "while") || condition.is_empty() || java_header_opens_class_body(&before) {
            return None;
        }
        // Only where no statement follows to become the body.
        let next = (row + 1..self.text.lines_len().min(row + 200)).find_map(|r| {
            let text = self.text.slice(self.text.line_start_offset(r)..self.text.line_end_offset(r)).to_string();
            (!text.trim().is_empty()).then_some(text)
        });
        if next.is_some_and(|line| !line.trim_start().starts_with('}')) {
            return None;
        }
        let indent: String = before.chars().take_while(|c| matches!(c, ' ' | '\t')).collect();
        let tab = self.mode.tab_size();
        let level = if tab.hard_tabs { "\t".to_owned() } else { " ".repeat(tab.tab_size.max(1)) };
        let head = format!(") {{\n{indent}{level}");
        Some((caret..line_end, format!("{head}\n{indent}}}"), head.len()))
    }

    pub(super) fn backspace(&mut self, action: &Backspace, window: &mut Window, cx: &mut Context<Self>) {
        // Junction: the completion list stays while its word shrinks.
        let listed = M::completion_passes(self, false);
        self.backspace_edit(action, window, cx);
        if let Some(passed) = listed {
            M::refilter_completion(self, passed, window, cx);
        }
    }

    fn backspace_edit(&mut self, _: &Backspace, window: &mut Window, cx: &mut Context<Self>) {
        // Nothing to delete at the start of the text. Propagate so an ancestor
        // (e.g. a command palette navigating back a level) can act on it.
        // This is harmless when nothing upstream is bound to backspace. With multiple
        // cursors the others can still delete, so only the lone-cursor case
        // propagates.
        if self.selections.is_single() && self.active_selection().is_empty() && self.cursor() == 0 {
            cx.propagate();
            return;
        }

        // Junction: Smart Keys' "Unindent on Backspace".
        if self.is_editable()
            && let Some((range, replacement)) = self.unindent_on_backspace()
        {
            let before = *self.active_selection();
            self.undo_manager.break_transaction_coalescing();
            self.replace_text_in_ranges(&[(range.clone(), replacement.clone())], window, cx);
            self.set_cursor_to(range.start + replacement.len());
            self.update_preferred_column();
            self.undo_manager.record_selections(vec![before], self.selections.iter().copied().collect());
            self.pause_blink_cursor(cx);
            cx.notify();
            return;
        }

        // Junction: Kotlin's template braces, raw string quotes, type
        // argument brackets and empty lambdas.
        if self.is_editable()
            && let Some(range) = self.kotlin_backspace_range()
        {
            let utf16 = self.range_to_utf16(&range);
            self.replace_text_in_range_silent(Some(utf16), "", window, cx);
            return;
        }

        // Pair deletion follows automatic closing rules, independently of
        // structural brackets used by Enter.
        if self.mode.is_auto_close()
            && self.selections.is_single()
            && self.active_selection().is_empty()
        {
            let off = self.cursor();
            let deletion = self.mode.language_config().and_then(|rules| {
                rules.closing_pairs().filter(|(open, close, _)| self.pairs_allowed(open, close)).find_map(|(open, close, not_in)| {
                    if !self.text_before_matches(off, open) || !self.text_after_matches(off, close)
                    {
                        return None;
                    }
                    let start = off - open.len();
                    let generated = self
                        .mode
                        .auto_closed_pairs()
                        .contains(start..off, off..off + close.len());
                    if self.is_escaped_at(start)
                        || (!generated && not_in.contains(&M::editing_syntax_context(self, start)))
                    {
                        return None;
                    }
                    Some(start..off + close.len())
                })
            });
            if let Some(range) = deletion {
                let utf16 = self.range_to_utf16(&range);
                self.replace_text_in_range_silent(Some(utf16), "", window, cx);
                return;
            }
        }

        self.delete_selections(
            false,
            EditIntent::Backspace,
            |s, offset| s.previous_boundary(offset)..offset,
            window,
            cx,
        );
    }

    pub(super) fn delete(&mut self, _: &Delete, window: &mut Window, cx: &mut Context<Self>) {
        self.delete_selections(
            false,
            EditIntent::DeleteForward,
            |s, offset| offset..s.next_boundary(offset),
            window,
            cx,
        );
    }

    pub(super) fn delete_to_beginning_of_line(
        &mut self,
        _: &DeleteToBeginningOfLine,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.delete_selections(
            true,
            EditIntent::Atomic,
            |s, offset| {
                let mut start = s.start_of_line_at(offset, s.line_end_affinity_at(offset));
                if start == offset {
                    start = start.saturating_sub(1);
                }
                start..offset
            },
            window,
            cx,
        );
    }

    pub(super) fn delete_to_end_of_line(
        &mut self,
        _: &DeleteToEndOfLine,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.delete_selections(
            true,
            EditIntent::Atomic,
            |s, offset| {
                let mut end = s.end_of_line_at(offset, s.line_end_affinity_at(offset));
                if end == offset {
                    end = (end + 1).clamp(0, s.text.len());
                } else if s.is_multi_line()
                    && s.text.char_at(end) == Some('\n')
                    && s.text.slice(offset..end).to_string().bytes().all(|b| b == b' ' || b == b'\t')
                {
                    // Junction: IntelliJ's `CutLineActionHandler`: with only
                    // blanks left on the line, its line break goes too.
                    end += 1;
                }
                offset..end
            },
            window,
            cx,
        );
    }

    pub(super) fn delete_previous_word(
        &mut self,
        _: &DeleteToPreviousWordStart,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.delete_selections(
            true,
            EditIntent::Atomic,
            |s, offset| {
                let start = s.previous_start_of_word_at(offset);
                s.word_delete_line_stops(offset, start, false)..offset
            },
            window,
            cx,
        );
    }

    /// Junction: in a multi-line input, IntelliJ's line stops for Delete
    /// to Word Start / End (`EditorActionUtil.getRangeToWordStart` /
    /// `getRangeToWordEnd`, both with `CaretStop.BOTH` lines): at a line's
    /// start (end) only its line break goes; otherwise no further than the
    /// line's start (end). Forwards over blanks it stops where the next
    /// word starts (IDEA-211756). `to` is the word boundary found.
    fn word_delete_line_stops(&self, offset: usize, to: usize, forward: bool) -> usize {
        if !self.is_multi_line() {
            return to;
        }
        let row = self.text.offset_to_point(offset).row;
        if forward {
            let mut line_end = self.text.line_end_offset(row);
            // A CRLF line break goes as one.
            let break_end = (line_end + 1).min(self.text.len());
            if line_end > 0 && self.text.char_at(line_end - 1) == Some('\r') {
                line_end -= 1;
            }
            if offset >= line_end {
                return break_end.max(offset);
            }
            let mut end = offset;
            while end < line_end && self.text.char_at(end).is_some_and(|c| c == ' ' || c == '\t') {
                end += 1;
            }
            if end > offset {
                return end;
            }
            to.min(line_end)
        } else {
            let line_start = self.text.line_start_offset(row);
            if offset <= line_start {
                let crlf = offset >= 2 && self.text.char_at(offset - 2) == Some('\r');
                return offset.saturating_sub(if crlf { 2 } else { 1 });
            }
            to.max(line_start)
        }
    }

    pub(super) fn delete_next_word(
        &mut self,
        _: &DeleteToNextWordEnd,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.delete_selections(
            true,
            EditIntent::Atomic,
            |s, offset| {
                let end = s.next_end_of_word_at(offset);
                offset..s.word_delete_line_stops(offset, end, true)
            },
            window,
            cx,
        );
    }

    pub(super) fn enter(&mut self, action: &Enter, window: &mut Window, cx: &mut Context<Self>) {
        if M::handle_context_menu_action(self, Box::new(action.clone()), window, cx) {
            return;
        }

        // Clear inline completion on enter (user chose not to accept it)
        if M::has_inline_completion(self) {
            M::clear_inline_completion(self, cx);
        }

        // In multi-line mode with `submit_on_enter` enabled, a plain `Enter`
        // (without Shift) is treated as submit: propagate the action and emit
        // PressEnter without inserting a newline. `Shift+Enter` still inserts
        // a newline.
        let insert_newline = self.is_multi_line() && (!self.submit_on_enter || action.shift);

        if insert_newline {
            if !self.selections.is_single() {
                // Insert a newline (with per-line indent) at every cursor.
                self.selections.merge_overlapping();
                let selections: Vec<CursorSelection> = self.selections.iter().copied().collect();
                let mut edits: Vec<(Range<usize>, String)> = Vec::with_capacity(selections.len());
                for sel in &selections {
                    let indent = if self.is_code_editor() {
                        self.indent_of_next_line_at(sel.cursor_offset())
                    } else {
                        String::new()
                    };
                    edits.push((sel.start..sel.end, format!("\n{}", indent)));
                }
                edits.sort_by_key(|(range, _)| range.start);
                self.replace_text_in_ranges(&edits, window, cx);
                self.pause_blink_cursor(cx);
            } else {
                // Bracket split: Enter between `{|}` produces `{\n  \n}`
                // with the cursor on the middle line. Controlled by smart_indent,
                // independently of automatic closing.
                // Skipped inside strings and comments: splitting there would
                // restructure literal text.
                let mut split = false;
                if let Some((range, replacement, caret)) =
                    self.comment_on_enter().or_else(|| self.string_on_enter()).or_else(|| self.brace_on_enter())
                {
                    let before = *self.active_selection();
                    self.undo_manager.break_transaction_coalescing();
                    self.replace_text_in_ranges(&[(range, replacement)], window, cx);
                    self.set_cursor_to(caret);
                    self.update_preferred_column();
                    self.undo_manager
                        .record_selections(vec![before], self.selections.iter().copied().collect());
                    self.pause_blink_cursor(cx);
                    split = true;
                }
                if !split && self.is_code_editor() && self.active_selection().is_empty() {
                    if let Some(rules) = self.mode.language_config() {
                        if self.mode.is_smart_indent()
                            && M::editing_syntax_context(self, self.cursor())
                                == crate::input::SyntaxContext::Code
                        {
                            let off = self.cursor();
                            // Junction: `>|</a>` ending a start tag that spans
                            // lines splits around the tag's own indent.
                            let tag_indent = if self.text_after_matches(off, "</") && self.text_before_matches(off, ">") {
                                self.markup_tag_indent(&rules, off).filter(|(_, kind)| *kind != crate::input::language_config::TagIndent::Align).map(|(indent, _)| indent)
                            } else {
                                None
                            };
                            // Junction: a Kotlin lambda's `{ |}`, `{ x -> |}`
                            // splits too, without the spaces around the caret
                            // (KotlinEnterHandler).
                            let lambda = self.kotlin_lambda_gap(off);
                            let is_pair = lambda.is_some() || tag_indent.is_some() || rules.brackets.iter().any(|p| {
                                !p.open.is_empty()
                                    && !p.close.is_empty()
                                    && p.open != p.close
                                    && self.text_before_matches(off, p.open.as_ref())
                                    && self.text_after_matches(off, p.close.as_ref())
                            }) || {
                                // Junction: `<a>|</a>` too.
                                let affinity = self.line_end_affinity_at(off);
                                let (start, end) = (self.start_of_line_at(off, affinity), self.end_of_line_at(off, affinity));
                                rules.splits_on_enter(
                                    &self.text.slice(start..off).to_string(),
                                    &self.text.slice(off..end).to_string(),
                                )
                            };
                            if is_pair {
                                // Base indent: leading whitespace only.
                                let line_end_affinity = self.line_end_affinity_at(off);
                                let line_start = self.start_of_line_at(off, line_end_affinity);
                                let mut indent = String::new();
                                for c in self.text.slice(line_start..).chars() {
                                    if !c.is_whitespace() || c == '\n' || c == '\r' {
                                        break;
                                    }
                                    indent.push(c);
                                }
                                if let Some(tag_indent) = tag_indent {
                                    indent = tag_indent;
                                } else if self.code_continuation.is_some() {
                                    // Junction: `{|}` ending a header that
                                    // spans lines splits at its first line.
                                    let before = self.text.slice(line_start..off).to_string();
                                    let row = self.text.offset_to_point(line_start).row;
                                    if let Some(started) = self.finished_statement_indent(row, before.trim()) {
                                        indent = started;
                                    }
                                }
                                // Extra level only with smart indent enabled.
                                let mut inner = indent.clone();
                                if self.mode.is_smart_indent() {
                                    let tab = self.mode.tab_size();
                                    if tab.hard_tabs {
                                        inner.push('\t');
                                    } else {
                                        for _ in 0..tab.tab_size {
                                            inner.push(' ');
                                        }
                                    }
                                }
                                let new_line_text = format!("\n{inner}\n{indent}");
                                let (start, end) = lambda.unwrap_or((off, off));
                                let range = (start != end).then(|| self.range_to_utf16(&(start..end)));
                                self.replace_text_in_range_silent(range, &new_line_text, window, cx);
                                self.set_cursor_to(start + 1 + inner.len());
                                self.update_preferred_column();
                                let cursors = self.selections.iter().copied().collect::<Vec<_>>();
                                self.undo_manager
                                    .record_selections(cursors.clone(), cursors);
                                self.pause_blink_cursor(cx);
                                split = true;
                            }
                        }
                    }
                }
                if !split {
                    // Get current line indent
                    let indent = if self.is_code_editor() {
                        self.indent_after_comment_end().unwrap_or_else(|| self.indent_of_next_line())
                    } else {
                        "".to_string()
                    };

                    // Junction: the spaces after the caret don't go down with
                    // the rest of the line (IntelliJ's EnterHandler), in code.
                    let range = self.spaces_after_caret_in_code().map(|range| self.range_to_utf16(&range));

                    // Add newline and indent
                    let new_line_text = format!("\n{}", indent);
                    self.replace_text_in_range_silent(range, &new_line_text, window, cx);
                    self.pause_blink_cursor(cx);
                }
            }
        } else {
            // Single line input or submit-on-enter: just emit the event
            // (e.g.: in a dialog to confirm, or a chat textarea to send).
            self.undo_manager.break_transaction_coalescing();
            cx.propagate();
        }

        cx.emit(InputEvent::PressEnter {
            secondary: action.secondary,
            shift: action.shift,
        });
    }

    /// Junction: IntelliJ's Start New Line (`StartNewLineAction`): every
    /// caret moves to the end of its line and Enter runs there, so the new
    /// line gets the language's indent (an open `{`, an XML start tag, the
    /// file's indent unit). Carets on one line make one new line.
    pub fn start_new_line(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.is_multi_line() {
            return;
        }
        M::hide_context_menu(self, cx);
        let mut ends: Vec<usize> = self
            .selections
            .iter()
            .map(|sel| self.text.line_end_offset(self.text.offset_to_point(sel.cursor_offset()).row))
            .collect();
        // The active caret's line stays first.
        let active = ends[0];
        ends.sort_unstable();
        ends.dedup();
        ends.retain(|end| *end != active);
        ends.insert(0, active);
        self.undo_manager.break_transaction_coalescing();
        let carets = ends.into_iter().map(|end| CursorSelection::new(self.selections.generate_id(), end, end)).collect();
        self.selections.replace_all(carets);
        self.enter(&Enter { secondary: false, shift: false }, window, cx);
    }

    /// Junction: IntelliJ's Start New Line Before Current
    /// (`StartNewLineBeforeAction`): a blank line above every caret's line,
    /// the caret on it at the indent End would give it (Smart Keys' "End on
    /// blank line moves caret to indent position"). One undo step.
    pub fn start_new_line_before(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.is_multi_line() {
            return;
        }
        M::hide_context_menu(self, cx);
        let before: Vec<CursorSelection> = self.selections.iter().copied().collect();
        let row_of = |s: &Self, sel: &CursorSelection| s.text.offset_to_point(sel.cursor_offset()).row;
        let mut rows: Vec<usize> = before.iter().map(|sel| row_of(self, sel)).collect();
        rows.sort_unstable();
        rows.dedup();
        let code = self.is_code_editor() && self.smart_end;
        let mut edits = Vec::with_capacity(rows.len());
        let mut carets = Vec::with_capacity(rows.len());
        let mut delta = 0;
        for &row in &rows {
            let start = self.text.line_start_offset(row);
            let indent = if code { self.proper_indent(row, "").unwrap_or_default() } else { String::new() };
            carets.push((row, start + delta + indent.len()));
            delta += indent.len() + 1;
            edits.push((start..start, format!("{indent}\n")));
        }
        // The active caret's line stays first.
        let active = row_of(self, &before[0]);
        let mut after: Vec<CursorSelection> = Vec::with_capacity(carets.len());
        for (_, at) in carets.iter().filter(|(row, _)| *row == active).chain(carets.iter().filter(|(row, _)| *row != active)) {
            after.push(CursorSelection::new(self.selections.generate_id(), *at, *at));
        }
        self.undo_manager.break_transaction_coalescing();
        self.undo_manager.begin_transaction_with(EditIntent::Atomic);
        self.replace_text_in_ranges(&edits, window, cx);
        self.selections.replace_all(after);
        self.update_preferred_column();
        self.undo_manager.record_selections(before, self.selections.iter().copied().collect());
        self.undo_manager.commit_transaction();
        self.pause_blink_cursor(cx);
        cx.notify();
    }

    /// Junction: IntelliJ's Split Line (`SplitLineAction`): Enter at every
    /// caret, the caret staying where it was, before the line break. With
    /// only whitespace before every caret, the line's indent is copied onto
    /// a new line above instead and the caret ends that line.
    pub fn split_line(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.is_multi_line() {
            return;
        }
        M::hide_context_menu(self, cx);
        self.selections.merge_overlapping();
        let starts: Vec<usize> = self
            .selections
            .iter()
            .map(|sel| self.text.line_start_offset(self.text.offset_to_point(sel.start).row))
            .collect();
        let blank_before = self.selections.iter().zip(&starts).all(|(sel, &start)| {
            sel.is_empty() && self.text.slice(start..sel.start).chars().all(|c| c == ' ' || c == '\t')
        });
        if blank_before {
            let before: Vec<CursorSelection> = self.selections.iter().copied().collect();
            let mut order: Vec<usize> = (0..before.len()).collect();
            order.sort_by_key(|&i| before[i].start);
            let mut edits = Vec::with_capacity(order.len());
            let mut at = vec![0; before.len()];
            let mut delta = 0;
            for &i in &order {
                let (start, caret) = (starts[i], before[i].start);
                let indent = self.text.slice(start..caret).to_string();
                at[i] = caret + delta;
                delta += indent.len() + 1;
                edits.push((start..start, format!("{indent}\n")));
            }
            self.undo_manager.break_transaction_coalescing();
            self.undo_manager.begin_transaction_with(EditIntent::Atomic);
            self.replace_text_in_ranges(&edits, window, cx);
            let after = before.iter().zip(&at).map(|(sel, &at)| CursorSelection::new(sel.id, at, at)).collect();
            self.selections.replace_all(after);
            self.update_preferred_column();
            self.undo_manager.record_selections(before, self.selections.iter().copied().collect());
            self.undo_manager.commit_transaction();
            self.pause_blink_cursor(cx);
            cx.notify();
            return;
        }
        let len = self.text.len();
        self.enter(&Enter { secondary: false, shift: false }, window, cx);
        if self.text.len() == len {
            return;
        }
        // Each caret now starts the line Enter made: back before its break.
        let after: Vec<CursorSelection> = self
            .selections
            .iter()
            .map(|sel| {
                let start = self.text.line_start_offset(self.text.offset_to_point(sel.cursor_offset()).row);
                let at = start.saturating_sub(1);
                CursorSelection::new(sel.id, at, at)
            })
            .collect();
        self.selections.replace_all(after);
        self.update_preferred_column();
        cx.notify();
    }

    pub fn clean(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.replace_text("", window, cx);
        self.set_selection(0, 0);
        self.scroll_to(0, None, cx);
    }

    pub(super) fn escape(&mut self, action: &Escape, window: &mut Window, cx: &mut Context<Self>) {
        if M::handle_context_menu_action(self, Box::new(action.clone()), window, cx) {
            return;
        }

        // Escape also dismisses a request whose popup has not arrived yet.
        M::hide_context_menu(self, cx);

        // Collapse extra cursors back to the active one first.
        if !self.selections.is_single() {
            self.undo_manager.break_transaction_coalescing();
            self.selections.remove_all_but_active();
            cx.notify();
            return;
        }

        // Clear inline completion on escape
        if M::has_inline_completion(self) {
            M::clear_inline_completion(self, cx);
            return; // Consume the escape, don't propagate
        }
        M::clear_inline_completion(self, cx);

        // The handles and the edit menu are the topmost surface to dismiss.
        if self.touch_selection().is_some() {
            self.dismiss_touch_selection(cx);
            return;
        }

        if self.ime_marked_range.is_some() {
            self.unmark_text(window, cx);
        }

        if self.clean_on_escape {
            return self.clean(window, cx);
        }

        cx.propagate();
    }

    /// Show the right-click context menu as a native OS menu.
    pub(crate) fn handle_right_click_menu(
        &mut self,
        position: Point<Pixels>,
        offset: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.disabled {
            return;
        }
        if crate::GlobalState::is_in_deferred_context(cx) {
            return;
        }

        if !self.active_selection().contains(offset) {
            self.move_to(offset, None, cx);
        }

        if self.is_code_editor() {
            M::on_hover_definition(self, offset, window, cx);
        }

        if let Some(handler) = self.context_menu_handler.clone() {
            let capabilities = self.context_menu_capabilities();
            cx.defer_in(window, move |_, window, cx| {
                handler(NativeMenu::new(), capabilities, position, window, cx);
            });
        }
    }

    pub(super) fn add_cursor_above(
        &mut self,
        _: &AddCursorAbove,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.add_cursor_vertical(-1, cx);
    }

    pub(super) fn add_cursor_below(
        &mut self,
        _: &AddCursorBelow,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.add_cursor_vertical(1, cx);
    }

    /// Add a new cursor one display line above (`move_lines < 0`) or below each
    /// existing cursor, preserving the column. Cursors that would not move (at
    /// the first/last display row) or that would duplicate an existing cursor
    /// are skipped.
    fn add_cursor_vertical(&mut self, move_lines: isize, cx: &mut Context<Self>) {
        if !self.is_multi_line() {
            return;
        }

        self.pause_blink_cursor(cx);
        // Changing the cursor set ends the editing gesture that came before it.
        self.undo_manager.break_transaction_coalescing();

        let sources: Vec<(usize, Option<(Pixels, usize)>, bool)> = self
            .selections
            .iter()
            .map(|sel| {
                (
                    sel.cursor_offset(),
                    sel.column_anchor,
                    self.line_end_affinity_for(sel),
                )
            })
            .collect();
        let mut offsets: std::collections::HashSet<usize> =
            sources.iter().map(|(offset, _, _)| *offset).collect();

        let mut newest: Option<usize> = None;
        for (offset, anchor, line_end_affinity) in sources {
            let anchor = anchor.or_else(|| self.preferred_column_for(offset));
            let (target, _) = self.vertical_target(offset, anchor, line_end_affinity, move_lines);
            if target == offset || offsets.contains(&target) {
                continue;
            }
            offsets.insert(target);
            let id = self.selections.generate_id();
            let mut cursor = CursorSelection::new(id, target, target);
            cursor.column_anchor = anchor;
            self.selections.add(cursor);
            newest = Some(target);
        }

        if let Some(newest) = newest {
            self.scroll_to(newest, None, cx);
        }
        cx.notify();
    }

    /// Add an additional collapsed cursor at `offset`.
    ///
    /// Rejected when `offset` lands inside an existing selection or exactly on
    /// an existing cursor.
    /// Junction: IntelliJ's Add or Remove Caret (Alt+Shift+click): the
    /// caret at `offset` goes unless it's the only one; otherwise a caret
    /// is added there as the primary one. Whether one was added.
    pub(super) fn toggle_cursor_at(&mut self, offset: usize, cx: &mut Context<Self>) -> bool {
        if !self.is_multi_line() {
            return false;
        }
        let at = self.selections.iter().position(|s| s.cursor_offset() == offset);
        if let Some(i) = at {
            if self.selections.len() > 1 {
                self.undo_manager.break_transaction_coalescing();
                self.selections.remove(i);
                cx.notify();
            }
            return false;
        }
        self.undo_manager.break_transaction_coalescing();
        let id = self.selections.generate_id();
        let mut selection = CursorSelection::new(id, offset, offset);
        selection.column_anchor = self.preferred_column_for(offset);
        self.selections.add_primary(selection);
        self.selections.merge_overlapping();
        cx.notify();
        true
    }

    /// Junction: the continuation indent Enter adds for another attribute
    /// of a start tag spanning lines; `None` adds one indent level.
    pub fn set_markup_continuation(&mut self, indent: Option<String>) {
        self.markup_continuation = indent;
    }

    /// Junction: the continuation indent Enter adds after a line that
    /// leaves its statement unfinished; `None` adds none.
    pub fn set_code_continuation(&mut self, indent: Option<String>) {
        self.code_continuation = indent;
    }

    /// Junction: whether a declaration's parameters (`align`) and a record
    /// header's components (`align_records`) line up with the first one,
    /// and what Enter adds after one when they don't (`None`: a level).
    pub fn set_parameter_layout(&mut self, align: bool, align_records: bool, unaligned: Option<String>) {
        self.align_parameters = [align, align_records];
        self.parameter_indent = unaligned;
    }

    /// Junction: Code Style's Java "Indent 'case' branches".
    pub fn set_indent_case(&mut self, indent: bool) {
        self.indent_case = indent;
    }

    /// Junction: whether Enter lines up a call's next argument with the
    /// first one rather than adding the continuation indent.
    pub fn set_align_arguments(&mut self, align: bool) {
        self.align_arguments = align;
    }

    /// Junction: IntelliJ's Toggle Insert/Overwrite (`setInsertMode`).
    pub fn toggle_overwrite(&mut self, cx: &mut Context<Self>) {
        self.overwrite = !self.overwrite;
        cx.notify();
    }

    pub fn is_overwrite(&self) -> bool {
        self.overwrite
    }

    /// Junction: a keystroke in Overwrite mode, IntelliJ's
    /// `insertStringAtCaret(…, toProcessOverwriteMode)`: a selection is
    /// replaced, otherwise as many characters after each caret as were
    /// typed, never past the line end. Typed plainly, as `TypedHandler`
    /// does then: no pairing or skipping over closers.
    fn overwrite_typed(&mut self, new_text: &str, intent: Option<EditIntent>, window: &mut Window, cx: &mut Context<Self>) {
        self.selections.merge_overlapping();
        let before: Vec<CursorSelection> = self.selections.iter().copied().collect();
        let count = new_text.chars().count();
        let mut edits: Vec<(Range<usize>, String)> = before
            .iter()
            .map(|sel| {
                if sel.start != sel.end {
                    return (sel.start..sel.end, new_text.to_owned());
                }
                let line_end = self.text.line_end_offset(self.text.offset_to_point(sel.start).row);
                let mut end = sel.start;
                for _ in 0..count {
                    match self.text.char_at(end).filter(|_| end < line_end) {
                        Some(c) => end += c.len_utf8(),
                        None => break,
                    }
                }
                (sel.start..end, new_text.to_owned())
            })
            .collect();
        edits.sort_by_key(|(range, _)| range.start);
        let selected = before.iter().any(|sel| sel.start != sel.end);
        let intent = intent.unwrap_or(if selected { EditIntent::Atomic } else { EditIntent::Overwrite });
        self.undo_manager.begin_transaction_with(intent);
        self.undo_manager.set_pending_intent(intent);
        self.replace_text_in_ranges(&edits, window, cx);
        // Each caret after its text, keeping its id.
        let mut shift = 0isize;
        let mut carets = Vec::with_capacity(edits.len());
        for (range, text) in &edits {
            carets.push((range.start, (range.start as isize + shift) as usize + text.len()));
            shift += text.len() as isize - range.len() as isize;
        }
        let after: Vec<CursorSelection> = before
            .iter()
            .map(|sel| {
                let at = carets.iter().find(|(start, _)| *start == sel.start).map_or(sel.start, |&(_, at)| at);
                CursorSelection::new(sel.id, at, at)
            })
            .collect();
        self.selections.replace_all(after);
        self.update_preferred_column();
        self.undo_manager.record_selections(before, self.selections.iter().copied().collect());
        self.undo_manager.commit_transaction();
        let at = self.cursor() - new_text.len().min(self.cursor());
        M::on_text_typed(self, &(at..at), new_text, window, cx);
        self.scroll_to(self.cursor(), None, cx);
        cx.notify();
    }

    /// Junction: see [`PasteHook`]; `None` pastes the text as it is.
    pub fn set_paste_hook(&mut self, hook: Option<PasteHook>) {
        self.paste_hook = hook;
    }

    /// Junction: the word (double click) or line (triple click) at the
    /// caret an Alt+Shift+click just added; the other carets stay.
    fn select_at_new_caret(&mut self, offset: usize, click_count: usize, cx: &mut Context<Self>) {
        if !self.last_press_created_caret {
            self.selecting = false;
            return;
        }
        let range = if click_count == 2 {
            super::selection::word_range(&self.text, offset)
        } else {
            Some(super::selection::line_range(&self.text, offset))
        };
        let Some(range) = range else { return };
        self.set_selection(range.start, range.end);
        self.selected_word_range = (click_count == 2).then(|| *self.active_selection());
        self.selections.merge_overlapping();
        cx.notify();
    }

    #[cfg(test)]
    pub(super) fn add_cursor_at(&mut self, offset: usize, cx: &mut Context<Self>) {
        if !self.is_multi_line() {
            return;
        }

        for sel in self.selections.iter() {
            if sel.contains(offset) {
                return;
            }
            if sel.is_collapsed() && sel.cursor_offset() == offset {
                return;
            }
        }

        self.undo_manager.break_transaction_coalescing();
        let id = self.selections.generate_id();
        let mut selection = CursorSelection::new(id, offset, offset);
        selection.column_anchor = self.preferred_column_for(offset);
        self.selections.add(selection);
        cx.notify();
    }

    /// Build a columnar (block) selection spanning the rows between the two
    /// points, one selection per display row at the same column span.
    ///
    /// The span keeps the columns the pointer sat past the end of a short row, so a row
    /// that runs out of text does not narrow the block for the rows that do reach that
    /// far. Each row is then clipped to its own end, selecting as much of the span as it
    /// actually has.
    pub(super) fn build_columnar_selection(
        &mut self,
        start: ColumnarPoint,
        end: ColumnarPoint,
        cx: &mut Context<Self>,
    ) {
        if !self.is_multi_line() {
            return;
        }

        self.undo_manager.break_transaction_coalescing();

        let start = self.columnar_row_column(start);
        let end = self.columnar_row_column(end);
        self.build_columnar_rows(start, end, false, cx);
        if self.column_mode {
            // Shift+click and Shift+arrows carry on from this block.
            self.column_keys = Some((start, end, self.selection_spans()));
        }
    }

    fn selection_spans(&self) -> Vec<Range<usize>> {
        self.selections.iter().map(|s| s.start..s.end).collect()
    }

    /// Junction: Column Selection Mode's block anchor and head, kept while
    /// the selections are the ones that block made; otherwise the caret.
    fn column_block_ends(&self) -> ((usize, usize), (usize, usize)) {
        match &self.column_keys {
            Some((anchor, head, made)) if *made == self.selection_spans() => (*anchor, *head),
            _ => {
                let at = self.columnar_row_column(ColumnarPoint::new(self.cursor(), 0));
                (at, at)
            }
        }
    }

    /// The columnar point at display `(row, column)`, the column possibly
    /// past the row's end.
    fn columnar_point_at(&self, (row, column): (usize, usize)) -> ColumnarPoint {
        let offset = self.text.clip_offset(self.display_map.display_row_column_to_offset(row, column), Bias::Left);
        let reached = self.columnar_row_column(ColumnarPoint::new(offset, 0)).1;
        ColumnarPoint::new(offset, column.saturating_sub(reached))
    }

    /// Junction: a block from display (row, column) `start` to `end`, one
    /// selection a row; the carets on `end`'s side, and with `head_first`
    /// the one on `end`'s row the active one.
    fn build_columnar_rows(&mut self, start: (usize, usize), end: (usize, usize), head_first: bool, cx: &mut Context<Self>) {
        let reversed = end.1 < start.1;
        let ((start_row, start_col), (end_row, end_col)) = (start, end);
        let (start_row, end_row) = (start_row.min(end_row), start_row.max(end_row));
        let (start_col, end_col) = (start_col.min(end_col), start_col.max(end_col));

        let mut new_selections = Vec::with_capacity(end_row - start_row + 1);
        for row in start_row..=end_row {
            let sel_start = self
                .display_map
                .display_row_column_to_offset(row, start_col);
            let sel_end = self.display_map.display_row_column_to_offset(row, end_col);
            let id = self.selections.generate_id();
            let sel_start = self.text.clip_offset(sel_start, Bias::Left);
            let sel_end = self.text.clip_offset(sel_end, Bias::Left);
            let mut selection = CursorSelection::new(id, sel_start, sel_end);
            selection.reversed = reversed && sel_start < sel_end;
            new_selections.push(selection);
        }
        if head_first {
            let head = new_selections.remove(end.0 - start_row);
            new_selections.insert(0, head);
        }

        if let Some(base) = &self.column_add_base {
            new_selections.extend(base.iter().copied());
        }
        self.selections.replace_all(new_selections);
        if self.column_add_base.is_some() {
            self.selections.merge_overlapping();
        }
        cx.notify();
    }

    /// Junction: Column Selection Mode on or off (Edit › Column Selection
    /// Mode, IntelliJ's `EditorToggleColumnMode`).
    pub fn set_column_mode(&mut self, on: bool, cx: &mut Context<Self>) {
        self.column_mode = on;
        self.column_keys = None;
        cx.notify();
    }

    pub fn column_mode(&self) -> bool {
        self.column_mode
    }

    /// Junction: Shift+arrows in Column Selection Mode grow a block from the
    /// caret, a row or a column at a time, past short lines' ends too.
    pub(super) fn grow_column_block(&mut self, rows: isize, columns: isize, cx: &mut Context<Self>) {
        let (anchor, head) = self.column_block_ends();
        let last_row = self.display_map.display_row_count().saturating_sub(1);
        let head = (
            head.0.saturating_add_signed(rows).min(last_row),
            head.1.saturating_add_signed(columns),
        );
        self.build_columnar_rows(anchor, head, true, cx);
        self.column_keys = Some((anchor, head, self.selection_spans()));
    }

    /// Resolve a columnar point to the display row it is on and the column it reaches,
    /// counting the columns beyond the row's end so a short row keeps the full span.
    fn columnar_row_column(&self, point: ColumnarPoint) -> (usize, usize) {
        let display_point = self.display_map.offset_to_wrap_display_point(point.offset);
        let row = self
            .display_map
            .wrap_row_to_display_row(display_point.row)
            .unwrap_or_else(|| {
                self.display_map
                    .nearest_visible_display_row(display_point.row)
            });

        (row, display_point.column + point.columns_past_line_end)
    }

    pub(super) fn on_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // A token that consumed the press (a double click selecting it) must
        // not also place the caret.
        if window.default_prevented() {
            return;
        }
        self.undo_manager.break_transaction_coalescing();
        // Input has its own text selection; suppress the window-level text
        // selection (Root) so it does not start a drag from here.
        crate::global_state::GlobalState::suppress_text_selection(cx);

        // Clear inline completion on any mouse interaction
        M::clear_inline_completion(self, cx);
        // A tap on the touch selection asks for its menu back. Any other press
        // places the caret or starts a new drag, and the handles and the menu
        // no longer belong to what is selected.
        if event.button == MouseButton::Left
            && event.click_count == 1
            && self.reopen_edit_menu_at(event.position, cx)
        {
            return;
        }
        self.dismiss_touch_selection(cx);

        // If there have IME marked range and is empty (Means pressed Esc to abort IME typing)
        // Clear the marked range.
        if let Some(ime_marked_range) = &self.ime_marked_range {
            if ime_marked_range.len() == 0 {
                self.ime_marked_range = None;
            }
        }

        // Junction: a click on a collapsed fold's placeholder opens it, as in
        // IntelliJ.
        if event.button == MouseButton::Left && !event.modifiers.shift {
            if let Some(line) = self.fold_chip_at(event.position) {
                self.display_map.set_folded(line, false);
                cx.notify();
                return;
            }
        }

        self.selecting = true;
        let (offset, line_end_affinity, columns_past_line_end) =
            self.resolve_mouse_position(event.position);

        if M::on_click(self, event, offset, window, cx) {
            return;
        }

        // Junction: IntelliJ's EditorImpl. The double / triple click of an
        // Alt+Shift+click that added a caret selects the word / line at
        // that caret, keeping the others; after one that removed a caret it
        // does nothing.
        let toggle_caret = event.button == MouseButton::Left
            && event.modifiers.alt
            && event.modifiers.shift
            && self.is_multi_line();
        if event.click_count == 1 {
            self.last_press_created_caret = false;
        } else if toggle_caret {
            self.select_at_new_caret(offset, event.click_count, cx);
            return;
        }

        // Triple click to select line
        if event.button == MouseButton::Left && event.click_count >= 3 {
            self.select_line(offset, window, cx);
            return;
        }

        // Double click to select word
        if event.button == MouseButton::Left && event.click_count == 2 {
            self.select_word(offset, window, cx);
            // A double tap is touch's other way to select a word, and it
            // gets the handles and the menu like a long press does.
            if crate::GlobalState::is_touch_press(cx) {
                self.keep_touch_selection(cx);
            }
            return;
        }

        // Show Mouse context menu
        if event.button == MouseButton::Right {
            if self.enable_context_menu {
                if !self.active_selection().contains(offset) {
                    self.move_to(offset, None, cx);
                }
                self.pending_context_menu = Some((event.position, offset));
            }
            return;
        }

        // Multi-cursor placement, multi-line only.
        if self.is_multi_line() && event.button == MouseButton::Left {
            // Junction: in Column Selection Mode a plain drag selects a block.
            if self.column_mode && !event.modifiers.alt && !event.modifiers.shift {
                self.column_select_start = Some(ColumnarPoint::new(offset, columns_past_line_end));
                self.selecting = true;
                self.move_to_with_affinity(offset, None, line_end_affinity, cx);
                return;
            }
            // Junction: Shift+click there grows the block from its anchor
            // (the caret when there is none), as IntelliJ.
            if self.column_mode && event.modifiers.shift && !event.modifiers.alt {
                let anchor = self.columnar_point_at(self.column_block_ends().0);
                self.column_select_start = Some(anchor);
                self.selecting = true;
                self.build_columnar_selection(anchor, ColumnarPoint::new(offset, columns_past_line_end), cx);
                return;
            }
            if event.modifiers.alt && event.modifiers.shift {
                // Junction: IntelliJ's default keymap. Alt+Shift+click adds a
                // caret there, or removes the one there (EditorAddOrRemoveCaret);
                // a drag after adding selects from the new caret, with Ctrl a
                // block added to the other carets
                // (EditorAddRectangularSelectionOnMouseDrag). A drag after
                // removing does nothing, as EditorImpl.
                let base = event.modifiers.control.then(|| self.selections.iter().copied().collect::<Vec<_>>());
                if self.toggle_cursor_at(offset, cx) {
                    self.last_press_created_caret = true;
                    self.selecting = true;
                    self.column_add_base = base;
                    self.column_select_start = event.modifiers.control.then(|| ColumnarPoint::new(offset, columns_past_line_end));
                } else {
                    self.selecting = false;
                }
                return;
            } else if event.modifiers.alt {
                // Alt+drag selects a block (EditorCreateRectangularSelectionOnMouseDrag);
                // a click alone places the caret. Linux also accepts
                // Ghostty's Ctrl+Alt.
                self.column_select_start = Some(ColumnarPoint::new(offset, columns_past_line_end));
                self.selecting = true;
                self.move_to_with_affinity(offset, None, line_end_affinity, cx);
                return;
            }
        }

        if event.modifiers.shift {
            self.select_to_with_affinity(offset, line_end_affinity, cx);
        } else {
            self.move_to_with_affinity(offset, None, line_end_affinity, cx)
        }
    }

    pub(super) fn on_mouse_up(
        &mut self,
        event: &MouseUpEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if event.button == MouseButton::Right {
            if let Some((position, offset)) = self.pending_context_menu.take() {
                self.handle_right_click_menu(position, offset, window, cx);
            }
        }
        if self.active_selection().is_empty() {
            self.active_selection_mut().reversed = false;
        }
        self.selecting = false;
        self.selected_word_range = None;
        self.column_select_start = None;
        self.column_add_base = None;
        self.auto_scroll.stop();
    }

    pub(super) fn on_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Check if mouse is within bounds
        let within_bounds = self
            .last_bounds
            .as_ref()
            .map(|bounds| bounds.contains(&event.position))
            .unwrap_or(false);

        if !within_bounds {
            // Clear hover when mouse leaves the input
            M::pointer_left(self, cx);
            return;
        }

        let (offset, _) = self.index_for_mouse_position(event.position);
        // Junction: the column past the line's end the pointer is in, 0 over
        // the text. There is no symbol out there.
        let half = self.last_layout.as_ref().map_or(px(0.), |layout| layout.space_width / 2.);
        let past_end = self.resolve_mouse_position(event.position + point(half, px(0.))).2;
        M::on_mouse_move(self, offset, past_end, event, window, cx);
    }

    pub(super) fn on_scroll_wheel(
        &mut self,
        event: &ScrollWheelEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let line_height = self
            .last_layout
            .as_ref()
            .map(|layout| layout.line_height)
            .unwrap_or(window.line_height());
        let delta = event.delta.pixel_delta(line_height);

        let old_offset = self.scroll_handle.offset();
        self.update_scroll_offset(Some(old_offset + delta), cx);

        // Only stop propagation if the offset actually changed
        if self.scroll_handle.offset() != old_offset {
            cx.stop_propagation();
        }

        // Junction: scrolling closes the popup, as in IntelliJ; Quick
        // Documentation asked for from the keyboard stays.
        if self.diagnostic_popover.is_some() {
            M::clear_hover_state(self, cx);
        } else {
            M::pointer_left(self, cx);
        }
        // The handles follow the text; the menu would sit over whatever
        // scrolls underneath it, so it steps aside until the finger lifts.
        self.edit_menu_on_scroll(event.touch_phase, cx);
    }

    pub(super) fn update_scroll_offset(
        &mut self,
        offset: Option<Point<Pixels>>,
        cx: &mut Context<Self>,
    ) {
        let mut offset = offset.unwrap_or(self.scroll_handle.offset());
        let safe_y_range =
            (-self.scroll_size.height + self.input_bounds.size.height).min(px(0.0))..px(0.);

        offset.y = if self.is_single_line() {
            px(0.)
        } else {
            offset.y.clamp(safe_y_range.start, safe_y_range.end)
        };
        offset.x = clamp_horizontal_scroll_offset(
            offset.x,
            self.scroll_size.width,
            self.input_bounds.size.width,
            self.text_align,
        );
        if self.scroll_handle.offset() != offset {
            self.scroll_handle.set_offset(offset);
            cx.notify();
        }
    }

    /// Scroll to make the given offset visible.
    ///
    /// If `direction` is Some, will keep edges at the same side.
    pub(crate) fn scroll_to(
        &mut self,
        offset: usize,
        direction: Option<MoveDirection>,
        cx: &mut Context<Self>,
    ) {
        let padding = if direction.is_some() {
            ScrollPadding::SurroundingLines
        } else {
            ScrollPadding::Minimal
        };
        self.scroll_to_with_padding(offset, direction, padding, cx);
    }

    /// Reveal an offset with independently chosen direction restriction and padding.
    /// Search uses surrounding lines without restricting movement to match order.
    pub(crate) fn scroll_to_with_padding(
        &mut self,
        offset: usize,
        direction: Option<MoveDirection>,
        padding: ScrollPadding,
        cx: &mut Context<Self>,
    ) {
        let Some(last_layout) = self.last_layout.as_ref() else {
            return;
        };
        let Some(bounds) = self.last_bounds.as_ref() else {
            return;
        };

        let mut scroll_offset = self.scroll_handle.offset();
        let was_offset = scroll_offset;
        let line_height = last_layout.line_height;

        let point = self.text.offset_to_point(offset);

        let row = point.row;

        // Resolve the wrapped row even when the target is outside the last layout.
        let display_pos = self
            .display_map
            .buffer_pos_to_display_pos(crate::input::BufferPoint::new(row, point.column));
        let row_offset_y = line_height * display_pos.row;

        // For Right alignment use 0 margin: the cursor indicator is clamped inside bounds
        // in layout_cursors, so shifting the text here would cause a first-click visual jump.
        let safety_margin = match last_layout.text_align {
            TextAlign::Left => RIGHT_MARGIN,
            TextAlign::Right => px(0.),
            TextAlign::Center => CURSOR_WIDTH,
        };
        if let Some(vi) = last_layout
            .visible_buffer_lines
            .iter()
            .position(|&line| line == row)
        {
            let line = &last_layout.lines[vi];
            let local_offset = offset.saturating_sub(last_layout.visible_line_byte_offsets[vi]);
            if let Some(pos) = line.position_for_index(local_offset, last_layout, false) {
                let bounds_width = bounds.size.width - last_layout.line_number_width;
                let col_offset_x = pos.x;
                if col_offset_x - safety_margin < -scroll_offset.x {
                    // If the position is out of the visible area, scroll to make it visible
                    scroll_offset.x = -col_offset_x + safety_margin;
                } else if col_offset_x + safety_margin > -scroll_offset.x + bounds_width {
                    scroll_offset.x = -(col_offset_x - bounds_width + safety_margin);
                }
            }
        }

        // Scroll the row into view. Use the same edge clearance helper as
        // `TextElement::layout_cursors` so both scroll-into-view paths agree
        // (a mismatch flickered on `Down` at end-of-buffer with a small
        // `cursor_surrounding_lines` override).
        let edge_height =
            if matches!(padding, ScrollPadding::SurroundingLines) && self.is_code_editor() {
                super::element::cursor_surrounding_padding(
                    self.mode.is_auto_grow(),
                    self.cursor_surrounding_lines,
                    super::element::viewport_visible_lines(bounds.size.height, line_height),
                    line_height,
                )
            } else {
                line_height
            };
        // Junction: the rows under `top_inset` (sticky lines) count as out
        // of view, as IntelliJ's `stickyPanelAdjust`.
        let inset = self.top_inset.min(bounds.size.height / 2.);
        if row_offset_y - edge_height + line_height < -scroll_offset.y + inset {
            // Scroll up
            scroll_offset.y = -row_offset_y + edge_height - line_height + inset;
        } else if row_offset_y + edge_height > -scroll_offset.y + bounds.size.height {
            // Scroll down
            scroll_offset.y = -(row_offset_y - bounds.size.height + edge_height);
        }

        // Avoid necessary scroll, when it was already in the correct position.
        if direction == Some(MoveDirection::Up) {
            scroll_offset.y = scroll_offset.y.max(was_offset.y);
        } else if direction == Some(MoveDirection::Down) {
            scroll_offset.y = scroll_offset.y.min(was_offset.y);
        }

        // Clamp the deferred target into the same safe range that
        // `update_scroll_offset` enforces on persist, so paint never shows an
        // over-scrolled frame before the post-paint clamp pulls it back.
        let safe_y_min = (-self.scroll_size.height + self.input_bounds.size.height).min(px(0.));
        scroll_offset.x = scroll_offset.x.min(px(0.));
        scroll_offset.y = scroll_offset.y.clamp(safe_y_min, px(0.));
        self.deferred_scroll_offset = Some(scroll_offset);
        cx.notify();
    }

    pub(super) fn show_character_palette(
        &mut self,
        _: &ShowCharacterPalette,
        window: &mut Window,
        _: &mut Context<Self>,
    ) {
        window.show_character_palette();
    }

    /// The text of every non-empty selection, in document order.
    fn selected_texts(&self) -> Vec<String> {
        let mut selections: Vec<CursorSelection> = self
            .selections
            .iter()
            .copied()
            .filter(|sel| !sel.is_empty())
            .collect();
        selections.sort_by_key(|sel| sel.start);
        selections
            .iter()
            .map(|sel| self.text.slice(*sel).to_string())
            .collect()
    }

    /// Junction: with no text selected, what IntelliJ's Copy and Cut take
    /// (`CopyAction.prepareSelectionToCopy`): each caret's whole visual line
    /// with its line break, overlapping ones merged; `None` when there is a
    /// selection or this isn't a code editor.
    fn line_copy_ranges(&self) -> Option<Vec<Range<usize>>> {
        if self.masked || !self.is_code_editor() || !self.is_multi_line() || self.selections.iter().any(|sel| !sel.is_empty()) {
            return None;
        }
        let len = self.text.len();
        let mut ranges: Vec<Range<usize>> = self
            .selections
            .iter()
            .map(|sel| {
                let line = self.visual_line_range(sel.start);
                line.start..(line.end + 1).min(len)
            })
            .collect();
        ranges.sort_by_key(|r| r.start);
        let mut merged: Vec<Range<usize>> = Vec::with_capacity(ranges.len());
        for range in ranges {
            match merged.last_mut() {
                Some(last) if range.start <= last.end => last.end = last.end.max(range.end),
                _ => merged.push(range),
            }
        }
        Some(merged)
    }

    /// Junction: the clipboard text for [`Self::line_copy_ranges`], ending
    /// with a line break even on the last line, remembered so a paste of it
    /// goes in above the caret's line.
    fn copy_lines(&self, ranges: &[Range<usize>], cx: &mut Context<Self>) {
        let mut text: String = ranges.iter().map(|r| self.text.slice(r.clone()).to_string()).collect();
        if !text.ends_with('\n') {
            text.push('\n');
        }
        *LINE_COPY.lock().unwrap_or_else(|e| e.into_inner()) = Some(text.clone());
        cx.write_to_clipboard(ClipboardItem::new_string(text));
    }

    pub(super) fn copy(&mut self, _: &Copy, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(ranges) = self.line_copy_ranges() {
            return self.copy_lines(&ranges, cx);
        }
        if !self.is_copyable() {
            return;
        }

        let texts = self.selected_texts();
        *LINE_COPY.lock().unwrap_or_else(|e| e.into_inner()) = None;

        cx.write_to_clipboard(ClipboardItem::new_string(texts.join("\n")));
    }

    pub(super) fn cut(&mut self, _: &Cut, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(ranges) = self.line_copy_ranges() {
            if !self.is_editable() {
                self.reject_readonly_edit(cx);
                return;
            }
            self.copy_lines(&ranges, cx);
            let edits: Vec<(Range<usize>, String)> = ranges.into_iter().map(|r| (r, String::new())).collect();
            self.undo_manager.set_pending_intent(EditIntent::Atomic);
            self.replace_text_in_ranges(&edits, window, cx);
            return;
        }
        if !self.is_copyable() {
            return;
        }

        let texts = self.selected_texts();
        *LINE_COPY.lock().unwrap_or_else(|e| e.into_inner()) = None;

        cx.write_to_clipboard(ClipboardItem::new_string(texts.join("\n")));

        self.undo_manager.set_pending_intent(EditIntent::Atomic);
        self.replace_text_in_range_silent(None, "", window, cx);
    }

    pub(super) fn paste(&mut self, _: &Paste, window: &mut Window, cx: &mut Context<Self>) {
        self.paste_clipboard(false, window, cx);
    }

    /// Junction: IntelliJ's Paste as Plain Text (`SimplePasteAction`): the
    /// clipboard goes in as `Paste` puts it (carets, whole lines) but the
    /// [`PasteHook`] is skipped, so nothing is reindented or imported.
    pub fn paste_plain(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.paste_clipboard(true, window, cx);
    }

    /// Junction: `Paste`, or with `plain` Paste as Plain Text, run from
    /// code (Paste from History).
    pub fn paste_clipboard(&mut self, plain: bool, window: &mut Window, cx: &mut Context<Self>) {
        if !self.is_editable() {
            self.reject_readonly_edit(cx);
            return;
        }
        if let Some(clipboard) = cx.read_from_clipboard() {
            self.insert_clipboard(clipboard, plain, window, cx);
            return;
        }
        // The synchronous read is empty on platforms whose clipboard is
        // asynchronous and permission-gated (the web), so fall back to the
        // real read. It has to start here, still inside the user activation
        // that dispatched `Paste`, or the browser refuses the read.
        let read = cx.read_from_clipboard_async();
        let target = self.paste_target();
        cx.spawn_in(window, async move |this, cx| match read.await {
            Ok(Some(clipboard)) => {
                this.update_in(cx, |this, window, cx| {
                    // The read can sit behind a permission prompt for as
                    // long as the user likes. If they edited, moved the
                    // caret or left the input meanwhile, the paste would
                    // land where they no longer mean it to; drop it, as the
                    // browser's own paste event only reaches the focused
                    // input too.
                    if this.is_editable()
                        && this.focus_handle.is_focused(window)
                        && this.paste_target() == target
                    {
                        this.insert_clipboard(clipboard, plain, window, cx);
                    }
                })
                .ok();
            }
            Ok(None) => {}
            Err(error) => tracing::warn!("failed to read the clipboard for paste: {error}"),
        })
        .detach();
    }

    /// Where a paste would go right now: the document as edited so far and
    /// the selections it would replace. Two equal targets mean an edit made
    /// for one still applies to the other.
    fn paste_target(&self) -> PasteTarget {
        PasteTarget {
            document_revision: self.document_revision,
            selections: self.selections.iter().copied().collect(),
        }
    }

    /// Inserts the clipboard text the way `Paste` does: one atomic edit,
    /// newlines dropped on a single-line input, one line per selection when
    /// the counts match on a multi-line one. A clipboard without text (an
    /// image, say) is left alone rather than replacing the selection with
    /// nothing. `plain` skips the [`PasteHook`].
    fn insert_clipboard(
        &mut self,
        clipboard: ClipboardItem,
        plain: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(mut new_text) = clipboard.text().filter(|text| !text.is_empty()) else {
            return;
        };
        // Junction: the clipboard's CRLF (Windows) goes in as the
        // document's separator, as IntelliJ's paste converts it.
        if self.is_code_editor() && new_text.contains('\r') {
            new_text = new_text.replace("\r\n", "\n").replace('\r', "\n");
        }
        let hook = self
            .paste_hook
            .clone()
            .filter(|_| !plain && self.is_code_editor() && self.selections.is_single() && new_text.contains('\n'));
        let Some(hook) = hook else {
            self.paste_text(new_text, window, cx);
            return;
        };
        // Junction: the paste and its indent fix are one undo step.
        self.undo_manager.begin_transaction();
        if let Some(pasted) = self.paste_text(new_text, window, cx) {
            let edits = hook(&self.text, pasted);
            if !edits.is_empty() {
                let caret = self.cursor();
                let shift: isize = edits
                    .iter()
                    .filter(|(range, _)| range.start < caret)
                    .map(|(range, text)| text.len() as isize - range.len() as isize)
                    .sum();
                self.undo_manager.set_pending_intent(EditIntent::Atomic);
                self.replace_text_in_ranges(&edits, window, cx);
                let caret = (caret as isize + shift).max(0) as usize;
                let id = self.selections.generate_id();
                self.selections.replace_all(vec![CursorSelection::new(id, caret, caret)]);
                self.scroll_to(self.cursor(), None, cx);
            }
        }
        self.undo_manager.commit_transaction();
    }

    /// The paste itself, as `Paste` does it; the pasted range when there
    /// was one caret.
    fn paste_text(&mut self, mut new_text: String, window: &mut Window, cx: &mut Context<Self>) -> Option<Range<usize>> {
        // A paste is one atomic edit, never part of a typing run.
        self.undo_manager.set_pending_intent(EditIntent::Atomic);

        if !self.is_multi_line() {
            new_text = new_text.replace('\n', "");
            self.replace_text_in_range_silent(None, &new_text, window, cx);
            self.scroll_to(self.cursor(), None, cx);
            return None;
        }

        // Junction: lines copied with nothing selected go in above each
        // caret's line, the carets staying put on theirs, as IntelliJ's
        // default "Paste a line copied with no selection: entire line
        // above the caret".
        let line_copy = LINE_COPY.lock().unwrap_or_else(|e| e.into_inner()).as_deref() == Some(new_text.as_str());
        if line_copy && self.is_code_editor() && self.selections.iter().all(|sel| sel.is_empty()) {
            let carets: Vec<usize> = self.selections.iter().map(|sel| sel.start).collect();
            let mut starts: Vec<usize> = carets.iter().map(|&c| self.visual_line_range(c).start).collect();
            starts.sort_unstable();
            starts.dedup();
            let edits: Vec<(Range<usize>, String)> = starts.iter().map(|&at| (at..at, new_text.clone())).collect();
            self.replace_text_in_ranges(&edits, window, cx);
            let moved: Vec<CursorSelection> = carets
                .iter()
                .map(|&c| {
                    let at = c + starts.iter().filter(|&&at| at <= c).count() * new_text.len();
                    CursorSelection::new(self.selections.generate_id(), at, at)
                })
                .collect();
            self.selections.replace_all(moved);
            self.selections.merge_overlapping();
            self.scroll_to(self.cursor(), None, cx);
            return (starts.len() == 1).then(|| starts[0]..starts[0] + new_text.len());
        }

        // Distribute one clipboard line per selection when the counts match.
        // Otherwise insert the whole clipboard text at each cursor.
        if !self.selections.is_single() {
            self.selections.merge_overlapping();
        }
        let lines: Vec<String> = new_text.split('\n').map(|s| s.to_string()).collect();
        let count = self.selections.len();
        if count > 1 && lines.len() == count {
            let mut selections: Vec<CursorSelection> = self.selections.iter().copied().collect();
            selections.sort_by_key(|sel| sel.start);
            let edits: Vec<(Range<usize>, String)> = selections
                .iter()
                .zip(lines)
                .map(|(sel, line)| (sel.start..sel.end, line))
                .collect();
            self.replace_text_in_ranges(&edits, window, cx);
            self.scroll_to(self.cursor(), None, cx);
            return None;
        }
        let single = self.selections.is_single();
        let start = self.selections.iter().map(|sel| sel.start.min(sel.end)).min().unwrap_or(0);
        self.replace_text_in_range_silent(None, &new_text, window, cx);
        self.scroll_to(self.cursor(), None, cx);
        (single && self.cursor() >= start).then(|| start..self.cursor())
    }

    /// The intent of a batch the caller did not label: inserting text at
    /// collapsed cursors is typing, anything else stands on its own.
    fn typing_intent(&self, edits: &[(Range<usize>, String)], new_text: &str) -> EditIntent {
        if !new_text.is_empty()
            && !new_text.contains(['\n', '\r'])
            && edits.iter().all(|(range, _)| range.is_empty())
        {
            EditIntent::Typing
        } else {
            EditIntent::Atomic
        }
    }

    /// Where a cursor stood before an edit made with this intent.
    ///
    /// Backspace and forward delete expand a collapsed cursor over the text
    /// they are about to remove, so the recorded cursor has to collapse back to
    /// the side it came from for undo to restore it where the user left it.
    fn collapse_for_intent(
        intent: EditIntent,
        mut selection: CursorSelection,
        range: &Range<usize>,
    ) -> CursorSelection {
        match intent {
            EditIntent::Backspace => selection.place_at(range.end, None),
            EditIntent::DeleteForward | EditIntent::Overwrite => selection.place_at(range.start, None),
            EditIntent::Typing | EditIntent::Atomic => {}
        }
        selection
    }

    /// Whether an edit rewrites the character before a collapsed cursor, as the
    /// macOS Korean IME does on each keystroke instead of marking text.
    fn rewrites_typed_char(
        &self,
        selection: CursorSelection,
        range: &Range<usize>,
        old_text: &str,
        new_text: &str,
    ) -> bool {
        !self.silent_replace_text
            && selection.is_collapsed()
            && selection.cursor_offset() == range.end
            && old_text.chars().count() == 1
            && !old_text.contains(['\n', '\r'])
            && !new_text.contains(['\n', '\r'])
    }

    fn push_history(
        &mut self,
        text: &Rope,
        range: &Range<usize>,
        new_text: &str,
        requested_intent: Option<EditIntent>,
        selection_before: CursorSelection,
        selection_after: Option<CursorSelection>,
    ) -> bool {
        self.document_revision = self.document_revision.wrapping_add(1);
        let token_delta = self.edit_tokens(range, new_text.len());
        if self.undo_manager.is_ignoring() {
            return false;
        }

        let range =
            text.clip_offset(range.start, Bias::Left)..text.clip_offset(range.end, Bias::Right);
        let old_text = text.slice(range.clone()).to_string();
        let new_range = range.start..range.start + new_text.len();

        // Junction: text typed over the selection starts an undo step that
        // the typing after it joins, as IntelliJ's typing commands merge.
        let typed_over = requested_intent.is_none()
            && !self.silent_replace_text
            && self.ime_marked_range.is_none()
            && !self.undo_manager.has_open_transaction()
            && !range.is_empty()
            && (selection_before.start..selection_before.end) == range
            && !new_text.is_empty()
            && !new_text.contains(['\n', '\r']);
        if typed_over {
            self.undo_manager.break_transaction_coalescing();
        }

        let intent = requested_intent.unwrap_or_else(|| {
            if range.is_empty()
                && old_text.is_empty()
                && !new_text.is_empty()
                && !new_text.contains(['\n', '\r'])
                || typed_over
                || self.rewrites_typed_char(selection_before, &range, &old_text, new_text)
            {
                EditIntent::Typing
            } else {
                EditIntent::Atomic
            }
        });

        let selection_before = Self::collapse_for_intent(intent, selection_before, &range);
        let selection_after =
            selection_after.unwrap_or_else(|| (new_range.end..new_range.end).into());

        let open_transaction = self.undo_manager.has_open_transaction();
        let mut change = Change::new(range, &old_text, new_range, new_text);
        change.token_delta = token_delta;
        let recorded = self.undo_manager.record_transaction(change, intent);
        // A batch records its own cursor sets. This covers a change that is a
        // transaction on its own.
        if recorded && !open_transaction {
            self.undo_manager
                .record_selections(vec![selection_before], vec![selection_after]);
        }
        recorded
    }

    pub(super) fn undo(&mut self, _: &Undo, window: &mut Window, cx: &mut Context<Self>) {
        self.replay_history(true, window, cx);
    }

    pub(super) fn redo(&mut self, _: &Redo, window: &mut Window, cx: &mut Context<Self>) {
        self.replay_history(false, window, cx);
    }

    fn replay_history(&mut self, undo: bool, window: &mut Window, cx: &mut Context<Self>) {
        if !self.is_editable() {
            return;
        }
        let replay = if undo {
            self.undo_manager.undo()
        } else {
            self.undo_manager.redo()
        };
        let Some(replay) = replay else {
            return;
        };
        // Junction: display folds are not document state.
        let token_aware = self.inline_tokens.as_ref().is_some_and(|store| !store.display)
            || replay
                .changes
                .iter()
                .any(|change| change.token_delta.is_some());
        let emit_events = self.emit_events;
        if token_aware {
            self.emit_events = false;
        }
        self.replaying_history = token_aware;
        self.undo_manager.set_ignoring(true);
        for change in &replay.changes {
            let (range, text) = if undo {
                (change.new_range.into(), &change.old_text)
            } else {
                (change.old_range.into(), &change.new_text)
            };
            let range_utf16 = self.range_to_utf16(&range);
            self.replace_text_in_range_silent(Some(range_utf16), text, window, cx);
            self.replay_tokens(&range, text.len(), change.token_delta.as_deref(), undo);
        }
        self.restore_selections(replay.selections);
        self.mode
            .restore_auto_closed_pairs(replay.auto_closed_pairs.unwrap_or_default());
        if token_aware {
            // Token replay bypasses IME normalization; a stale marked range
            // would otherwise describe text that no longer exists.
            self.ime_marked_range = None;
        }
        self.undo_manager.set_ignoring(false);
        self.replaying_history = false;
        self.emit_events = emit_events;
        if token_aware && emit_events {
            cx.emit(InputEvent::Change);
        }
        cx.notify();
    }

    /// Restore a set of selections captured in a transaction, clamping offsets
    /// to the current text length. `None` leaves the current selections as the
    /// replay left them.
    fn restore_selections(&mut self, selections: Option<Vec<CursorSelection>>) {
        let Some(selections) = selections else {
            return;
        };

        let len = self.text.len();
        let restored: Vec<CursorSelection> = selections
            .into_iter()
            .map(|mut sel| {
                sel.start = sel.start.min(len);
                sel.end = sel.end.min(len);
                sel
            })
            .collect();
        self.selections.replace_all(restored);
        self.selections.merge_overlapping();
    }

    /// Get byte offset of the cursor.
    ///
    /// The offset is the UTF-8 offset.
    pub fn cursor(&self) -> usize {
        if let Some(ime_marked_range) = &self.ime_marked_range {
            return ime_marked_range.end;
        }

        self.selections.active().cursor_offset()
    }

    /// Returns the active selection.
    pub(super) fn active_selection(&self) -> &CursorSelection {
        self.selections.active()
    }

    /// Returns a mutable reference to the active selection.
    pub(super) fn active_selection_mut(&mut self) -> &mut CursorSelection {
        self.selections.active_mut()
    }

    /// Sets the active selection to the given range, keeping its `reversed`
    /// and `column_anchor` state untouched.
    pub(super) fn set_selection(&mut self, start: usize, end: usize) {
        let range = self.normalize_token_range(start..end);
        let (start, end) = (range.start, range.end);
        let active = self.active_selection_mut();
        active.start = start;
        active.end = end;
    }

    /// Collapses the active selection to a cursor at the given offset,
    /// clearing `reversed`.
    pub(super) fn set_cursor_to(&mut self, offset: usize) {
        let offset = self.token_boundary(offset, Bias::Right);
        let active = self.active_selection_mut();
        active.start = offset;
        active.end = offset;
        active.reversed = false;
    }

    /// Visible row range in the last laid-out viewport, `None` before first layout.
    pub fn visible_row_range(&self) -> Option<std::ops::Range<usize>> {
        self.last_layout.as_ref().map(|l| l.visible_range.clone())
    }

    /// Junction: the first display row of a buffer line, folds and soft
    /// wraps counted (a folded-away line's nearest visible row).
    pub fn display_row_of_line(&self, line: usize) -> usize {
        self.display_map.buffer_line_to_display_row(line)
    }

    /// Junction: whether a buffer line is folded away, with no display row
    /// of its own. Gutter icons skip such lines rather than land on the row
    /// after the fold, as IntelliJ hides a collapsed region's markers.
    pub fn is_line_folded_away(&self, line: usize) -> bool {
        self.display_map.is_buffer_line_hidden(line)
    }

    /// Junction: the text of the visual line holding `offset`, from its
    /// first line's start to its last line's end, as IntelliJ's
    /// `EditorUtil.calcSurroundingRange`: a collapsed fold that starts or
    /// ends on it brings all its lines, a fold hiding whole lines below it
    /// brings those.
    pub fn visual_line_range(&self, offset: usize) -> Range<usize> {
        let line = self.text.offset_to_point(offset.min(self.text.len())).row;
        let (mut first, mut last) = (line, line);
        loop {
            let before = (first, last);
            for fold in self.display_map.folded_ranges() {
                if self.display_map.collapsed_fold_at(fold.start_line).is_some() {
                    if fold.start_line <= last && fold.end_line >= first {
                        first = first.min(fold.start_line);
                        last = last.max(fold.end_line);
                    }
                } else if (first..=last).contains(&fold.start_line) && fold.end_line > fold.start_line + 1 {
                    last = last.max(fold.end_line - 1);
                }
            }
            if before == (first, last) {
                break;
            }
        }
        self.text.line_start_offset(first)..self.text.line_end_offset(last)
    }

    /// Current scroll offset of the editor viewport.
    pub fn scroll_offset(&self) -> gpui::Point<gpui::Pixels> {
        self.scroll_handle.offset()
    }

    /// Junction: whether the viewport shows the end of the text (a pending
    /// offset counts as applied), as IntelliJ's console asks before
    /// following new output.
    pub fn scrolled_to_end(&self) -> bool {
        let y = self.deferred_scroll_offset.map_or_else(|| self.scroll_handle.offset().y, |o| o.y);
        let bottom = (self.input_bounds.size.height - self.scroll_size.height).min(px(0.));
        y <= bottom + px(2.)
    }

    /// Set scroll offset of the editor viewport.
    ///
    /// The offset will be clamped to the valid range, and applied after the next layout.
    pub fn set_scroll_offset(&mut self, offset: gpui::Point<gpui::Pixels>, cx: &mut Context<Self>) {
        self.deferred_scroll_offset = Some(offset);
        cx.notify();
    }

    /// Laid-out line height; `None` before first layout.
    pub fn line_height(&self) -> Option<gpui::Pixels> {
        self.last_layout.as_ref().map(|l| l.line_height)
    }

    /// Returns the active selection as a byte range into the text.
    ///
    /// With multiple cursors, this reads only the active selection.
    ///
    /// The range is empty (`start == end`) when no text is selected; in
    /// that case the offset equals `cursor()`. Byte offsets are measured
    /// in the underlying rope's byte units.
    pub fn selected_range(&self) -> std::ops::Range<usize> {
        (*self.selections.active()).into()
    }

    pub fn select_all(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.undo_manager.break_transaction_coalescing();
        self.selections.remove_all_but_active();
        self.set_selection(0, self.text.len());
        cx.notify();
    }

    /// Set the selected range using UTF-8 byte offsets, removing additional cursors.
    ///
    /// Non-empty ranges expand to character boundaries. Empty ranges remain empty and are
    /// clipped to the preceding character boundary.
    /// Junction: one selection from `anchor` to `head` with the caret at
    /// `head` (backwards when `head` comes first), scrolled into view.
    pub fn select_between(&mut self, anchor: usize, head: usize, cx: &mut Context<Self>) {
        self.undo_manager.break_transaction_coalescing();
        let anchor = self.text.clip_offset(anchor, Bias::Left);
        let head = self.text.clip_offset(head, Bias::Left);
        self.selections.remove_all_but_active();
        let sel = self.active_selection_mut();
        sel.start = anchor.min(head);
        sel.end = anchor.max(head);
        sel.reversed = head < anchor;
        sel.column_anchor = None;
        self.selected_word_range = None;
        self.update_preferred_column();
        self.scroll_to(head, None, cx);
        cx.notify();
    }

    /// Junction: select `range` with the caret left at `caret` (at either
    /// end or inside), as IntelliJ's Extend / Shrink Selection only change
    /// the selection. The view follows the caret, not the range's end.
    /// Shift+arrows then extend from the range's start, as IntelliJ's
    /// `getLeadSelectionOffset` for a caret inside the selection.
    pub fn set_selected_range_with_caret(&mut self, range: Range<usize>, caret: usize, cx: &mut Context<Self>) {
        self.set_selected_range(range, cx);
        let sel = self.active_selection_mut();
        let (start, end) = (sel.start, sel.end);
        if start < end && caret == start {
            sel.reversed = true;
        } else if start < caret && caret < end {
            sel.inner_caret = Some((start, end, caret));
        }
        self.update_preferred_column();
        self.scroll_to(self.cursor(), None, cx);
        cx.notify();
    }

    pub fn set_selected_range(&mut self, range: Range<usize>, cx: &mut Context<Self>) {
        let range = self.normalize_token_range(range);
        let end_bias = if range.start == range.end {
            Bias::Left
        } else {
            Bias::Right
        };
        let start = self.text.clip_offset(range.start, Bias::Left);
        let end = self.text.clip_offset(range.end, end_bias);

        self.move_to(start, None, cx);
        self.active_selection_mut().reversed = false;
        self.selected_word_range = None;
        self.select_to(end, cx);
    }

    /// Resolve a mouse position to a byte offset in the text.
    ///
    /// Also reports the caret's line-end affinity for that offset: `true` when the position
    /// landed on the wrap boundary of a non-final visual row, meaning the caret belongs at the
    /// end of that row rather than at the start of the next one. Callers that place or extend a
    /// selection must pass it on, or clicking past the last glyph of a wrapped row leaves a
    /// caret one row below the pointer.
    pub(crate) fn index_for_mouse_position(&self, position: Point<Pixels>) -> (usize, bool) {
        let (offset, line_end_affinity, _) = self.resolve_mouse_position(position);
        (offset, line_end_affinity)
    }

    /// Resolve a mouse position to a text offset, the caret affinity to use for it, and
    /// how many columns the pointer sits past the end of that row.
    ///
    /// Only a columnar selection needs the third value; everywhere else a position past
    /// the end of a row means the end of that row, and
    /// [`Self::index_for_mouse_position`] is the call to make.
    pub(crate) fn resolve_mouse_position(&self, position: Point<Pixels>) -> (usize, bool, usize) {
        // If the text is empty, always return 0
        if self.text.len() == 0 {
            return (0, false, 0);
        }

        let (Some(bounds), Some(last_layout)) =
            (self.last_bounds.as_ref(), self.last_layout.as_ref())
        else {
            return (0, false, 0);
        };

        let line_height = last_layout.line_height;
        let line_number_width = last_layout.line_number_width;

        // TIP: About the IBeam cursor
        //
        // If cursor style is IBeam, the mouse mouse position is in the middle of the cursor (This is special in OS)

        // The position is relative to the bounds of the text input
        //
        // bounds.origin:
        //
        // - included the input padding.
        // - included the scroll offset.
        let inner_position = position - bounds.origin - point(line_number_width, px(0.));

        let mut y_offset = last_layout.visible_top;
        // Position relative to the last line walked, kept for a pointer that ends up
        // below every line.
        let mut last_line_pos = None;

        // Traverse visible buffer lines (compact, no hidden entries)
        for (vi, (line_layout, _buffer_line)) in last_layout
            .lines
            .iter()
            .zip(last_layout.visible_buffer_lines.iter())
            .enumerate()
        {
            let line_start_offset = last_layout.visible_line_byte_offsets[vi];

            // Calculate line origin for this display row
            let line_origin = point(px(0.), y_offset);
            let pos = inner_position - line_origin;

            // Return offset by use closest_index_for_x if is single line mode.
            if self.is_single_line() {
                let local_index = line_layout.closest_index_for_x(pos.x, last_layout);
                // A single line never wraps, so there is no boundary to disambiguate.
                return (
                    self.resolve_index(line_start_offset + local_index),
                    false,
                    0,
                );
            }

            // Junction: on a collapsed fold's placeholder row, past where the
            // placeholder starts: before it on the placeholder's left half,
            // after it on its right half, then into the text after it.
            if let Some(chip) = last_layout
                .fold_chips
                .iter()
                .filter(|chip| {
                    chip.buffer_line == *_buffer_line
                        && pos.y >= chip.origin.y
                        && pos.y < chip.origin.y + line_height
                        && pos.x >= chip.origin.x
                })
                .last()
            {
                let offset = if pos.x < chip.origin.x + chip.width / 2. {
                    chip.span.start
                } else {
                    chip.span.end + chip.suffix.closest_index_for_x(pos.x - chip.suffix_x())
                };
                return (offset, false, 0);
            }

            // Check if mouse is in this line's bounds
            if let Some((local_index, line_end_affinity)) =
                line_layout.closest_index_for_position(pos, last_layout)
            {
                return (
                    self.resolve_index(line_start_offset + local_index),
                    line_end_affinity,
                    line_layout.columns_past_line_end(pos, last_layout),
                );
            } else if pos.y < px(0.) {
                // Mouse is above this line, return start of this line
                return (self.resolve_index(line_start_offset), false, 0);
            }

            y_offset += line_layout.size(line_height).height;
            last_line_pos = Some(pos);
        }

        // Clamp to the last laid-out row. Returning the end of the whole document
        // would select unseen text before drag autoscroll has reached it.
        let last_position = last_layout
            .lines
            .last()
            .zip(last_line_pos)
            .zip(last_layout.visible_line_byte_offsets.last())
            .map(|((line_layout, pos), line_start)| {
                let last_row_top = (line_layout.size(line_height).height - line_height).max(px(0.));
                let pos = point(pos.x, last_row_top);
                (
                    self.resolve_index(line_start + line_layout.len()),
                    false,
                    line_layout.columns_past_line_end(pos, last_layout),
                )
            });

        last_position.unwrap_or((self.text.len(), false, 0))
    }

    /// Junction: the first line of the collapsed fold whose placeholder is
    /// under `position`.
    fn fold_chip_at(&self, position: Point<Pixels>) -> Option<usize> {
        let (bounds, last_layout) = (self.last_bounds.as_ref()?, self.last_layout.as_ref()?);
        if last_layout.fold_chips.is_empty() {
            return None;
        }
        let inner = position - bounds.origin - point(last_layout.line_number_width, px(0.));
        let mut top = last_layout.visible_top;
        for (line_layout, &line) in last_layout.lines.iter().zip(last_layout.visible_buffer_lines.iter()) {
            for chip in last_layout.fold_chips.iter().filter(|chip| chip.buffer_line == line) {
                let pos = inner - point(px(0.), top) - chip.origin;
                if pos.x >= px(0.) && pos.x < chip.width && pos.y >= px(0.) && pos.y < last_layout.line_height {
                    return Some(self.text.offset_to_point(chip.span.start).row);
                }
            }
            top += line_layout.size(last_layout.line_height).height;
        }
        None
    }

    /// Map a display byte index back to a text offset, undoing the mask expansion when the input
    /// is masked.
    fn resolve_index(&self, index: usize) -> usize {
        if self.masked {
            self.text.char_index_to_offset(index / MASK_CHAR.len_utf8())
        } else {
            index.min(self.text.len())
        }
    }

    /// Returns a y offsetted point for the line origin.
    /// Select the text from the current cursor position to the given offset.
    ///
    /// The offset is the UTF-8 offset.
    ///
    /// Ensure the offset use self.next_boundary or self.previous_boundary to get the correct offset.
    /// Extend a single selection so its moving end lands at `offset`, flipping
    /// `reversed` when the ends cross. When a sticky `word_range` is given the
    /// selection is kept covering it.
    fn extend_selection(
        sel: &mut CursorSelection,
        offset: usize,
        word_range: Option<CursorSelection>,
    ) {
        if sel.reversed {
            sel.start = offset;
        } else {
            sel.end = offset;
        }

        if sel.end < sel.start {
            sel.reversed = !sel.reversed;
            std::mem::swap(&mut sel.start, &mut sel.end);
        }

        if let Some(word_range) = word_range {
            if sel.start > word_range.start {
                sel.start = word_range.start;
            }
            if sel.end < word_range.end {
                sel.end = word_range.end;
            }
        }
    }

    /// Extend only the active selection to `offset`. Used by mouse drag.
    pub(crate) fn select_to(&mut self, offset: usize, cx: &mut Context<Self>) {
        self.select_to_with_affinity(offset, false, cx);
    }

    /// Like [`Self::select_to`], but also carries the caret's line-end affinity.
    ///
    /// See [`Self::move_to_with_affinity`] for why the affinity travels with the offset. Note
    /// that plain [`Self::select_to`] clears the affinity: every offset it is given came from
    /// the text rather than from a visual position, so the caret has no reason to keep sticking
    /// to the end of a wrapped row.
    pub(crate) fn select_to_with_affinity(
        &mut self,
        offset: usize,
        line_end_affinity: bool,
        cx: &mut Context<Self>,
    ) {
        M::clear_inline_completion(self, cx);

        self.cursor_line_end_affinity = line_end_affinity;
        let offset = self.cursor_boundary(offset, Bias::Left);
        let word_range = self.selected_word_range;
        Self::extend_selection(self.active_selection_mut(), offset, word_range);
        let range = self.normalize_token_range(self.selected_range());
        self.set_selection(range.start, range.end);

        if self.active_selection().is_empty() {
            self.update_preferred_column();
        }
        cx.notify()
    }

    /// Extend every selection to the offset produced by `f`, then merge any
    /// selections that now overlap. Used by keyboard selection commands.
    fn select_all_cursors_to(
        &mut self,
        f: impl Fn(&Self, &CursorSelection) -> usize,
        cx: &mut Context<Self>,
    ) {
        self.select_all_cursors_to_with_affinity(|s, sel| (f(s, sel), false), false, cx);
    }

    /// Extend selections with caret affinity, preserving their column anchors even
    /// when vertical movement collapses a selection to a cursor.
    pub(super) fn select_all_cursors_to_with_affinity(
        &mut self,
        f: impl Fn(&Self, &CursorSelection) -> (usize, bool),
        preserve_column: bool,
        cx: &mut Context<Self>,
    ) {
        self.pause_blink_cursor(cx);
        self.undo_manager.break_transaction_coalescing();
        M::clear_inline_completion(self, cx);

        let mut active_affinity = false;
        let new_selections: Vec<CursorSelection> = self
            .selections
            .iter()
            .map(|sel| {
                let (offset, affinity) = f(self, sel);
                if sel.id == self.active_selection().id {
                    active_affinity = affinity;
                }
                let offset = self.cursor_boundary(offset, Bias::Left);
                let offset = self.step_out_of_collapsed_fold(offset, sel.cursor_offset());
                let mut new_sel = *sel;
                Self::extend_selection(&mut new_sel, offset, None);
                let range = self.normalize_token_range(new_sel.start..new_sel.end);
                new_sel.start = range.start;
                new_sel.end = range.end;
                if !preserve_column {
                    new_sel.column_anchor =
                        self.preferred_column_for_with_affinity(new_sel.cursor_offset(), affinity);
                } else if new_sel.column_anchor.is_none() {
                    new_sel.column_anchor = self.preferred_column_for_with_affinity(
                        sel.cursor_offset(),
                        self.line_end_affinity_for(sel),
                    );
                }
                new_sel
            })
            .collect();
        self.cursor_line_end_affinity = active_affinity;
        self.selections.replace_all(new_selections);
        self.selections.merge_overlapping();

        self.scroll_to(self.cursor(), None, cx);
        cx.notify()
    }

    /// Unselects the currently selected text.
    pub fn unselect(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.undo_manager.break_transaction_coalescing();
        let offset = self.cursor();
        self.set_cursor_to(offset);
        cx.notify()
    }

    #[inline]
    pub(super) fn offset_from_utf16(&self, offset: usize) -> usize {
        self.text.offset_utf16_to_offset(offset)
    }

    #[inline]
    pub(super) fn offset_to_utf16(&self, offset: usize) -> usize {
        self.text.offset_to_offset_utf16(offset)
    }

    #[inline]
    pub(crate) fn range_to_utf16(&self, range: &Range<usize>) -> Range<usize> {
        self.offset_to_utf16(range.start)..self.offset_to_utf16(range.end)
    }

    #[inline]
    pub(super) fn range_from_utf16(&self, range_utf16: &Range<usize>) -> Range<usize> {
        self.offset_from_utf16(range_utf16.start)..self.offset_from_utf16(range_utf16.end)
    }

    /// Junction: an offset inside a collapsed fold's placeholder moves to
    /// its near side coming from `from`: the end when moving forward, the
    /// start when moving back.
    ///
    /// A line end (End) goes on to the end of the row the placeholder is on,
    /// and a line start (Home) back to the start of it.
    pub(super) fn step_out_of_collapsed_fold(&self, offset: usize, from: usize) -> usize {
        let Some(span) = self.display_map.collapsed_span_containing(offset) else {
            return offset;
        };
        let row = self.text.offset_to_point(offset).row;
        if offset > from {
            if offset != self.text.line_end_offset(row) {
                return span.end;
            }
            let mut end = span.end;
            loop {
                let line_end = self.text.line_end_offset(self.text.offset_to_point(end).row);
                match self.display_map.collapsed_span_containing(line_end) {
                    Some(next) if next.end > end => end = next.end,
                    _ => return line_end,
                }
            }
        } else {
            let line_start = self.text.line_start_offset(row);
            let indent = self.text.slice_line(row).to_string();
            let indent = line_start + indent.len() - indent.trim_start().len();
            if offset != line_start && offset != indent {
                return span.start;
            }
            let mut start = span.start;
            loop {
                let row = self.text.offset_to_point(start).row;
                let line_start = self.text.line_start_offset(row);
                match self.display_map.collapsed_span_containing(line_start) {
                    Some(previous) if previous.start < start => start = previous.start,
                    _ if offset == line_start => return line_start,
                    _ => {
                        let text = self.text.slice_line(row).to_string();
                        return line_start + text.len() - text.trim_start().len();
                    }
                }
            }
        }
    }

    /// If offset falls on a hidden (folded) line, clamp backward to the end of
    /// the fold header line (last visible position before the fold).
    fn clamp_offset_to_visible_backward(&self, offset: usize) -> usize {
        // Junction: a collapsed fold is stepped over as a whole.
        if let Some(span) = self.display_map.collapsed_span_containing(offset) {
            return span.start;
        }
        let line = self.text.offset_to_point(offset).row;
        if self.display_map.is_buffer_line_hidden(line) {
            // Junction: what a placeholder leaves of its last line is in view.
            for fold in self.display_map.folded_ranges() {
                if line > fold.start_line
                    && line <= fold.end_line
                    && self.display_map.collapsed_fold_at(fold.start_line).is_none()
                {
                    return self.text.line_end_offset(fold.start_line);
                }
            }
        }
        offset
    }

    /// If offset falls on a hidden (folded) line, clamp forward to the start of
    /// the fold end line (first visible position after the fold).
    fn clamp_offset_to_visible_forward(&self, offset: usize) -> usize {
        if let Some(span) = self.display_map.collapsed_span_containing(offset) {
            return span.end;
        }
        let line = self.text.offset_to_point(offset).row;
        if self.display_map.is_buffer_line_hidden(line) {
            // Junction: what a placeholder leaves of its last line is in view.
            for fold in self.display_map.folded_ranges() {
                if line > fold.start_line
                    && line <= fold.end_line
                    && self.display_map.collapsed_fold_at(fold.start_line).is_none()
                {
                    return self.text.line_start_offset(fold.end_line);
                }
            }
        }
        offset
    }

    /// Clip a cursor/selection offset without splitting a CRLF newline. This does
    /// not alter the rope or its byte/UTF-16 conversion used for exact source APIs.
    pub(super) fn cursor_boundary(&self, offset: usize, bias: Bias) -> usize {
        let offset = self.token_boundary(self.text.clip_offset(offset, bias), bias);
        if offset > 0
            && self.text.char_at(offset - 1) == Some('\r')
            && self.text.char_at(offset) == Some('\n')
        {
            if bias == Bias::Left {
                offset - 1
            } else {
                offset + 1
            }
        } else {
            offset
        }
    }

    pub(super) fn previous_boundary(&self, offset: usize) -> usize {
        let offset = self.cursor_boundary(offset.saturating_sub(1), Bias::Left);
        self.clamp_offset_to_visible_backward(offset)
    }

    pub(super) fn next_boundary(&self, offset: usize) -> usize {
        let offset = self.cursor_boundary(offset.saturating_add(1), Bias::Right);
        self.clamp_offset_to_visible_forward(offset)
    }

    /// Returns the true to let InputElement to render cursor, when Input is focused and current BlinkCursor is visible.
    pub(crate) fn show_cursor(&self, window: &Window, cx: &App) -> bool {
        (self.focus_handle.is_focused(window) || M::is_context_menu_open(self, cx))
            && !self.disabled
            && self.blink_cursor.read(cx).visible()
            && window.is_window_active()
    }

    fn on_focus(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.blink_cursor.update(cx, |cursor, cx| {
            cursor.start(cx);
        });
        cx.emit(InputEvent::Focus);
    }

    fn on_blur(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if M::is_context_menu_open(self, cx) {
            return;
        }

        M::hide_context_menu(self, cx);
        self.undo_manager.break_transaction_coalescing();

        // NOTE: Do not cancel select, when blur.
        // Because maybe user want to copy the selected text by AppMenuBar (will take focus handle).

        M::clear_hover_state(self, cx);
        M::clear_inline_completion(self, cx);
        self.dismiss_touch_selection(cx);
        self.blink_cursor.update(cx, |cursor, cx| {
            cursor.stop(cx);
        });
        self.clamp_number_value(window, cx);
        cx.emit(InputEvent::Blur);
        cx.notify();
    }

    /// Clamp the number value to the `min`/`max` range, used on blur.
    ///
    /// Out-of-range values are allowed while typing (e.g. `1` is an
    /// intermediate state of `15` when min is 10), and clamped on blur.
    fn clamp_number_value(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.is_single_line() {
            return;
        }
        if !matches!(self.mask_pattern, MaskPattern::Number { .. }) {
            return;
        }
        if self.number_min.is_none() && self.number_max.is_none() {
            return;
        }

        let Ok(value) = self.unmask_value().parse::<f64>() else {
            return;
        };

        let clamped = match (self.number_min, self.number_max) {
            (Some(min), _) if value < min => min,
            (_, Some(max)) if value > max => max,
            _ => return,
        };

        // The clamped value must pass the `pattern`/`validate` check,
        // otherwise keep the value as is.
        let new_text = clamped.to_string();
        if !self.is_valid_input(&new_text, cx) {
            return;
        }

        let range = self.range_to_utf16(&(0..self.text.len()));
        self.replace_text_in_range_silent(Some(range), &new_text, window, cx);
    }

    pub(super) fn pause_blink_cursor(&mut self, cx: &mut Context<Self>) {
        self.blink_cursor.update(cx, |cursor, cx| {
            cursor.pause(cx);
        });
    }

    pub(super) fn on_drag_move(
        &mut self,
        event: &MouseMoveEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.text.len() == 0 {
            return;
        }

        if self.last_layout.is_none() {
            return;
        }

        if !self.focus_handle.is_focused(window) {
            return;
        }

        if !self.selecting {
            return;
        }

        self.auto_scroll.last_drag_position = Some(event.position);
        let (offset, line_end_affinity, columns_past_line_end) =
            self.resolve_mouse_position(event.position);
        if let Some(start) = self.column_select_start {
            let end = ColumnarPoint::new(offset, columns_past_line_end);
            self.build_columnar_selection(start, end, cx);
        } else {
            self.select_to_with_affinity(offset, line_end_affinity, cx);
        }

        if !self.is_single_line() {
            let delta = AutoScroll::compute_delta(event.position.y, self.input_bounds);
            // Input's ScrollHandle uses negative-y-is-down; negate the positive-towards-bottom delta.
            let scroll_delta = delta.map(|d| -d);
            self.auto_scroll.set(scroll_delta, cx, |delta, state, cx| {
                let current = state.scroll_handle.offset();
                state.update_scroll_offset(Some(point(current.x, current.y + delta)), cx);
                if let Some(pos) = state.auto_scroll.last_drag_position {
                    let (offset, line_end_affinity, columns_past_line_end) =
                        state.resolve_mouse_position(pos);
                    if let Some(start) = state.column_select_start {
                        let end = ColumnarPoint::new(offset, columns_past_line_end);
                        state.build_columnar_selection(start, end, cx);
                    } else {
                        state.select_to_with_affinity(offset, line_end_affinity, cx);
                    }
                }
            });
        }
    }

    /// Normalize the inserted text before applying it to the input.
    ///
    /// For number inputs (with [`MaskPattern::Number`]), this converts
    /// full-width number characters into their ASCII equivalents,
    /// e.g. `12。5` -> `12.5`.
    pub(super) fn normalize_input<'a>(&self, new_text: &'a str) -> Cow<'a, str> {
        let normalized = if matches!(self.mask_pattern, MaskPattern::Number { .. }) {
            normalize_number_input(new_text)
        } else {
            Cow::Borrowed(new_text)
        };

        if self.is_single_line() && normalized.contains(['\n', '\r']) {
            Cow::Owned(normalized.replace(['\n', '\r'], ""))
        } else {
            normalized
        }
    }

    pub(crate) fn is_valid_input(&self, new_text: &str, cx: &mut Context<Self>) -> bool {
        if new_text.is_empty() {
            return true;
        }

        if let Some(validate) = &self.validate {
            if !validate(new_text, cx) {
                return false;
            }
        }

        if !self.mask_pattern.is_valid(new_text) {
            return false;
        }

        let Some(pattern) = &self.pattern else {
            return true;
        };

        pattern.is_match(new_text)
    }

    /// Set the mask pattern for formatting the input text.
    ///
    /// The pattern can contain:
    /// - 9: Any digit or dot
    /// - A: Any letter
    /// - *: Any character
    /// - Other characters will be treated as literal mask characters
    ///
    /// Example: "(999)999-999" for phone numbers
    pub fn mask_pattern(mut self, pattern: impl Into<MaskPattern>) -> Self {
        self.mask_pattern = pattern.into();
        self.mask_pattern_set = true;
        if let Some(placeholder) = self.mask_pattern.placeholder() {
            self.placeholder = placeholder.into();
        }
        self
    }

    pub fn set_mask_pattern(
        &mut self,
        pattern: impl Into<MaskPattern>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.mask_pattern = pattern.into();
        self.mask_pattern_set = true;
        if let Some(placeholder) = self.mask_pattern.placeholder() {
            self.placeholder = placeholder.into();
        }
        cx.notify();
    }

    /// Apply the default numeric mask unless the caller explicitly selected a mask.
    pub fn ensure_number_mask(&mut self) {
        if self.mask_pattern_set {
            return;
        }
        self.mask_pattern = MaskPattern::Number {
            separator: None,
            fraction: None,
        };
    }

    pub(super) fn set_input_bounds(&mut self, new_bounds: Bounds<Pixels>, cx: &mut Context<Self>) {
        let wrap_width_changed = self.input_bounds.size.width != new_bounds.size.width;
        self.input_bounds = new_bounds;

        // Update display_map wrap_width if changed.
        if let Some(last_layout) = self.last_layout.as_ref() {
            if wrap_width_changed {
                let wrap_width = if !self.soft_wrap {
                    // None to disable wrapping (will use Pixels::MAX)
                    None
                } else {
                    last_layout.wrap_width
                };

                self.display_map.on_layout_changed(wrap_width, cx);
                if self.is_multi_line() {
                    self.mode.update_auto_grow(&self.display_map);
                }
                cx.notify();
            }
        }
    }

    /// Return the active selection's text, borrowed out of the [`Rope`]
    /// the state owns.
    ///
    /// See [`Self::selected_value`] when an owned string is wanted.
    pub fn selected_text(&self) -> RopeSlice<'_> {
        let range_utf16 = self.range_to_utf16(&self.selected_range());
        let range = self.range_from_utf16(&range_utf16);
        self.text.slice(range)
    }

    /// Return the rendered bounds for a UTF-8 byte range in the current input contents.
    ///
    /// Returns `None` when the requested range is not currently laid out or visible.
    pub fn range_to_bounds(&self, range: &Range<usize>) -> Option<Bounds<Pixels>> {
        let Some(last_layout) = self.last_layout.as_ref() else {
            return None;
        };

        let Some(last_bounds) = self.last_bounds else {
            return None;
        };

        let (_, _, start_pos) = self.line_and_position_for_offset(range.start);
        let (_, _, end_pos) = self.line_and_position_for_offset(range.end);

        let Some(start_pos) = start_pos else {
            return None;
        };
        let Some(end_pos) = end_pos else {
            return None;
        };

        Some(Bounds::from_corners(
            last_bounds.origin + start_pos,
            last_bounds.origin + end_pos + point(px(0.), last_layout.line_height),
        ))
    }

    /// Replace text in range in silent.
    ///
    /// This will not trigger any UI interaction, such as auto-completion.
    pub(crate) fn replace_text_in_range_silent(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.silent_replace_text = true;
        self.replace_text_in_range(range_utf16, new_text, window, cx);
        self.silent_replace_text = false;
    }

    /// Apply a batch of edits as one atomic history transaction.
    ///
    /// `edits` are `(byte range in the current pre-edit document, replacement)`
    /// pairs.
    pub(crate) fn replace_text_in_ranges(
        &mut self,
        edits: &[(Range<usize>, String)],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.is_editable()
            && let Some(linked) = self.linked_name_edits(edits)
        {
            // Junction: the linked names change with them, in one undo
            // step that coalesces as the edits alone would; each caret
            // stays only where its own edit leaves it.
            let intent = self.undo_manager.take_pending_intent().unwrap_or_else(|| {
                let typing = edits.iter().all(|(range, text)| range.is_empty() && !text.is_empty());
                if typing { EditIntent::Typing } else { EditIntent::Atomic }
            });
            self.undo_manager.begin_transaction_with(intent);
            self.undo_manager.set_pending_intent(intent);
            self.replace_text_in_ranges_unlinked(&linked.edits, window, cx);
            let len = self.text.len();
            let carets = linked.carets.iter().map(|&(id, at)| CursorSelection::new(id, at.min(len), at.min(len))).collect();
            self.selections.replace_all(carets);
            self.update_preferred_column();
            self.undo_manager.record_selections(Vec::new(), self.selections.iter().copied().collect());
            self.undo_manager.commit_transaction();
            self.linked_ranges = linked.after;
            return;
        }
        self.replace_text_in_ranges_unlinked(edits, window, cx);
    }

    fn replace_text_in_ranges_unlinked(
        &mut self,
        edits: &[(Range<usize>, String)],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if edits.is_empty() {
            return;
        }
        if !self.is_editable() {
            self.reject_readonly_edit(cx);
            return;
        }

        // Every edit invalidates provider responses for the previous document,
        // including deletion and indentation which do not trigger completion.
        M::hide_context_menu(self, cx);
        M::clear_inline_completion(self, cx);

        // Sort descending by start so applying front-of-vec first edits the
        // highest offsets first, leaving lower offsets unchanged.
        let mut sorted: Vec<(Range<usize>, &str)> = edits
            .iter()
            .map(|(range, text)| (self.normalize_token_range(range.clone()), text.as_str()))
            .collect();
        sorted.sort_by_key(|edit| std::cmp::Reverse(edit.0.start));
        if !self.token_spans().is_empty() && !self.display_folds() {
            let mut merged: Vec<(Range<usize>, &str)> = Vec::with_capacity(sorted.len());
            for (range, text) in sorted {
                if let Some(last) = merged
                    .last_mut()
                    .filter(|last| range.end > last.0.start || range == last.0)
                {
                    last.0.start = range.start.min(last.0.start);
                    last.0.end = range.end.max(last.0.end);
                } else {
                    merged.push((range, text));
                }
            }
            sorted = merged;
        }

        #[cfg(debug_assertions)]
        for pair in sorted.windows(2) {
            debug_assert!(
                pair[1].0.end <= pair[0].0.start,
                "replace_text_in_ranges requires disjoint ranges"
            );
        }

        // Wrap multiple edits in one explicit transaction so they undo as a
        // unit. A single edit records directly, which keeps it eligible for
        // the undo manager's typing coalescing.
        let requested_intent = self.undo_manager.take_pending_intent();
        let selection_before = *self.active_selection();
        let original_selections: Vec<CursorSelection> = self.selections.iter().copied().collect();
        // Snapshot the cursors before applying, so undo can restore them. A
        // delete has already expanded them over the text it removes, so they
        // collapse back to where the user left them.
        let selections_before: Vec<CursorSelection> = self
            .selections
            .iter()
            .map(|selection| {
                Self::collapse_for_intent(
                    requested_intent.unwrap_or(EditIntent::Atomic),
                    *selection,
                    &(selection.start..selection.end),
                )
            })
            .collect();
        let group = sorted.len() > 1;
        if group {
            self.undo_manager.begin_transaction();
        }

        let auto_closed_pairs_before = self.mode.auto_closed_pairs().clone();
        let mut recorded = false;
        // Several edits reach the highlighter as one batch, so it reparses
        // once for the change instead of once per edit.
        let mut highlighter_edits = Vec::new();
        for (range, new_text) in &sorted {
            let old_text = self.text.clone();
            self.mode.adjust_auto_closed_pair(range, new_text.len());
            self.text.replace(range.clone(), new_text);

            M::adjust_annotations(self, range, new_text.len());
            recorded |= self.push_history(
                &old_text,
                range,
                new_text,
                requested_intent,
                selection_before,
                None,
            );

            // Incremental, single-range updates must run per edit.
            self.display_map
                .adjust_folds_for_edit(&old_text, range, new_text);
            self.display_map
                .on_text_changed(&self.text, range, &Rope::from(*new_text), cx);

            if group {
                if self.is_code_editor() {
                    let edit =
                        super::mode::replacement_input_edit(&old_text, &self.text, range, new_text);
                    highlighter_edits.push((edit, self.text.clone()));
                }
            } else {
                self.mode.update_highlighter(
                    super::mode::HighlighterUpdate {
                        selected_range: range,
                        old_text: &old_text,
                        new_text: &self.text,
                        change_text: new_text,
                        force: true,
                    },
                    window,
                    cx,
                );

                self.update_fold_candidates_incremental(range, new_text);
            }
        }

        if group {
            self.mode
                .update_highlighter_batch::<M>(&highlighter_edits, window, cx);

            // Fold candidates are read from the reparsed document, so each
            // edit is located where it ended up once every edit was applied.
            // `sorted` runs from the highest offset down.
            let mut shift = 0isize;
            for (range, new_text) in sorted.iter().rev() {
                let start = (range.start as isize + shift) as usize;
                self.update_fold_candidates_incremental(&(start..start), new_text);
                shift += new_text.len() as isize - range.len() as isize;
            }

            self.undo_manager.commit_transaction();
        }

        // One observable update per batch instead of one per edit.
        if let Some(diagnostics) = self.mode.diagnostics_mut() {
            diagnostics.reset(&self.text)
        }
        M::refresh_language_features(self, window, cx);
        self.update_search(cx);

        // Compute the resulting cursors.
        // One collapsed cursor per edit, at the end of its inserted text.
        let mut ascending: Vec<(Range<usize>, &str)> = sorted.clone();
        ascending.sort_by_key(|edit| edit.0.start);
        let text_len = self.text.len();
        let mut delta: isize = 0;
        let mut edit_results = Vec::with_capacity(ascending.len());
        for (range, new_text) in &ascending {
            let offset = ((range.start as isize + delta) as usize + new_text.len()).min(text_len);
            edit_results.push((range.clone(), offset));
            delta += new_text.len() as isize - (range.end as isize - range.start as isize);
        }

        let mut used = vec![false; edit_results.len()];
        let mut new_selections: Vec<CursorSelection> = Vec::with_capacity(ascending.len());
        for selection in original_selections {
            if let Ok(index) = edit_results
                .binary_search_by_key(&(selection.start, selection.end), |(range, _)| {
                    (range.start, range.end)
                })
                && !used[index]
            {
                let offset = edit_results[index].1;
                used[index] = true;
                let mut selection = selection;
                selection.place_at(offset, None);
                new_selections.push(selection);
            }
        }
        for (index, (_, offset)) in edit_results.into_iter().enumerate() {
            if !used[index] {
                new_selections.push(CursorSelection::new(
                    self.selections.generate_id(),
                    offset,
                    offset,
                ));
            }
        }
        self.selections.replace_all(new_selections);
        self.selections.merge_overlapping();

        // Record the cursor snapshots for undo/redo restore.
        let selections_after: Vec<CursorSelection> = self.selections.iter().copied().collect();
        if recorded {
            self.undo_manager.record_auto_closed_pairs(
                auto_closed_pairs_before,
                self.mode.auto_closed_pairs().clone(),
            );
            self.undo_manager
                .record_selections(selections_before, selections_after);
        }

        self.ime_marked_range.take();
        self.update_preferred_column();
        self.dismiss_touch_selection(cx);
        if self.is_multi_line() {
            self.mode.update_auto_grow(&self.display_map);
        }
        if self.emit_events {
            cx.emit(InputEvent::Change);
        }
        cx.notify();
    }

    /// Update fold candidates from tree-sitter syntax tree (full extraction).
    /// Used only on initial load or language changes.
    fn update_fold_candidates(&mut self) {
        if !self.mode.is_folding() {
            return;
        }

        let fold_ranges = {
            let Some(highlighter_rc) = self.mode.highlighter() else {
                return;
            };
            let highlighter = highlighter_rc.borrow();
            let Some(highlighter) = highlighter.as_ref() else {
                return;
            };
            highlighter.fold_ranges(&self.text)
        };
        self.display_map.set_fold_candidates_in(&self.text, fold_ranges);
        self.apply_default_folds();
    }

    /// Incrementally update fold candidates after a text edit.
    /// Only traverses the edited region of the syntax tree instead of the full tree.
    fn update_fold_candidates_incremental(&mut self, edit_range: &Range<usize>, new_text: &str) {
        if !self.mode.is_folding() {
            return;
        }

        let Some(highlighter_rc) = self.mode.highlighter() else {
            return;
        };

        let highlighter = highlighter_rc.borrow();
        let Some(highlighter) = highlighter.as_ref() else {
            return;
        };

        // The new byte range in the updated text after the edit
        let new_end = edit_range.start + new_text.len();
        self.display_map.update_fold_candidates_for_edit(
            |range, text| highlighter.fold_ranges_for_edit(range, text),
            edit_range.start..new_end,
            &self.text,
        );
    }
}

impl<M: InputModeKind> EntityInputHandler for InputBaseState<M> {
    fn text_for_range(
        &mut self,
        range_utf16: Range<usize>,
        adjusted_range: &mut Option<Range<usize>>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<String> {
        let range = self.range_from_utf16(&range_utf16);
        adjusted_range.replace(self.range_to_utf16(&range));
        Some(self.text.slice(range).to_string())
    }

    fn selected_text_range(
        &mut self,
        _ignore_disabled_input: bool,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: self.range_to_utf16(&self.selected_range()),
            reversed: self.active_selection().reversed,
        })
    }

    fn marked_text_range(
        &self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Range<usize>> {
        self.ime_marked_range
            .map(|range| self.range_to_utf16(&range.into()))
    }

    fn unmark_text(&mut self, _window: &mut Window, _cx: &mut Context<Self>) {
        self.ime_marked_range = None;
        self.undo_manager.commit_transaction();
    }

    /// Replace text in range.
    ///
    /// - If the new text is invalid, it will not be replaced.
    /// - If `range_utf16` is not provided, the current selected range will be used.
    fn replace_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let requested_intent = self.undo_manager.take_pending_intent();
        if !self.is_editable() {
            self.reject_readonly_edit(cx);
            return;
        }
        let selection_before = *self.active_selection();
        // Committing a composition ends the transaction it opened, whether or
        // not the platform follows up with `unmark_text`.
        let ends_composition = self.ime_marked_range.is_some();

        self.pause_blink_cursor(cx);

        // NOTE: The normalization keeps the UTF-16 length, but may change the
        // UTF-8 byte length, so all the byte-offset calculations below must
        // use the normalized text.
        let new_text = if self.replaying_history {
            Cow::Borrowed(new_text)
        } else {
            self.normalize_input(new_text)
        };
        let new_text: &str = &new_text;

        if self.overwrite
            && range_utf16.is_none()
            && self.ime_marked_range.is_none()
            && !self.silent_replace_text
            && !self.replaying_history
            && self.is_multi_line()
            && !new_text.is_empty()
            && !new_text.contains(['\n', '\r'])
        {
            return self.overwrite_typed(new_text, requested_intent, window, cx);
        }

        let range = range_utf16
            .as_ref()
            .map(|range_utf16| self.range_from_utf16(range_utf16))
            .or(self.ime_marked_range.map(|range| {
                let range = self.range_to_utf16(&(range.start..range.end));
                self.range_from_utf16(&range)
            }))
            .unwrap_or(self.selected_range());
        let range = self.normalize_token_range(range);
        // Junction: a data class parameter's `val`, decided before the
        // keystroke as the typed `)` may only step over the existing one.
        let val_at = (range.is_empty()
            && range.start == self.cursor()
            && self.ime_marked_range.is_none()
            && !self.silent_replace_text
            && !self.replaying_history)
            .then(|| self.kotlin_val_target(new_text))
            .flatten();

        // Skip-over as a pure cursor move: a typed closer that already follows
        // the cursor moves past it without touching text or history, so Undo
        // never exposes a transient duplicate. Only for interactive single
        // keystrokes (current selection, no IME mark, not silent replays).
        // `take_pending_intent` above already consumed any request.
        if range.is_empty()
            && range.start == self.cursor()
            && self.ime_marked_range.is_none()
            && !self.silent_replace_text
            && self.is_code_editor()
            && self.selections.is_single()
            && self.active_selection().is_empty()
        {
            if let Some(target) = self.skip_over_target(new_text) {
                // Junction: the app's hook may take the keystroke instead, as
                // IntelliJ's XmlEqTypedHandler drops a `"` typed right after
                // the quotes `=` added, before any quote handler runs.
                if self
                    .typed_edit(&range, new_text)
                    .is_some_and(|edit| edit.text.is_empty() && edit.before == 0 && edit.replaces == 0)
                {
                    cx.notify();
                    return;
                }
                self.set_cursor_to(target);
                self.update_preferred_column();
                // Junction: typing a closer ends the completion lookup, as in
                // IntelliJ. Left open, its next Enter replaced the closer too.
                M::hide_context_menu(self, cx);
                if let Some(at) = val_at {
                    self.insert_kotlin_val(at, window, cx);
                }
                cx.notify();
                return;
            }
        }

        if self.is_multi_line() {
            let multi_cursor = range_utf16.is_none()
                && self.ime_marked_range.is_none()
                && !self.selections.is_single();
            if multi_cursor {
                self.selections.merge_overlapping();
                if let Some((edits, after)) = self.surround_edits_at_carets(new_text) {
                    let before: Vec<CursorSelection> = self.selections.iter().copied().collect();
                    let intent = requested_intent.unwrap_or(EditIntent::Atomic);
                    self.undo_manager.begin_transaction_with(intent);
                    self.undo_manager.set_pending_intent(intent);
                    self.replace_text_in_ranges(&edits, window, cx);
                    self.selections.replace_all(after);
                    self.update_preferred_column();
                    self.undo_manager.record_selections(before, self.selections.iter().copied().collect());
                    self.undo_manager.commit_transaction();
                    if !self.silent_replace_text {
                        M::on_text_typed(self, &range, new_text, window, cx);
                    }
                    cx.notify();
                    return;
                }
                if let Some((edits, carets)) = self.typed_edits_at_carets(new_text) {
                    // Junction: the app's typed edits at every caret, one undo.
                    let before: Vec<CursorSelection> = self.selections.iter().copied().collect();
                    let intent = requested_intent.unwrap_or(EditIntent::Atomic);
                    self.undo_manager.begin_transaction_with(intent);
                    self.undo_manager.set_pending_intent(intent);
                    self.replace_text_in_ranges(&edits, window, cx);
                    // Each caret keeps its id, so the active one stays active.
                    let after: Vec<CursorSelection> = before
                        .iter()
                        .map(|sel| {
                            let at = carets.iter().find(|(old, _)| *old == sel.start).map_or(sel.start, |&(_, new)| new);
                            CursorSelection::new(sel.id, at, at)
                        })
                        .collect();
                    self.selections.replace_all(after);
                    self.update_preferred_column();
                    self.undo_manager.record_selections(before, self.selections.iter().copied().collect());
                    self.undo_manager.commit_transaction();
                    if !self.silent_replace_text {
                        M::on_text_typed(self, &range, new_text, window, cx);
                    }
                    cx.notify();
                    return;
                }
                let mut edits: Vec<(Range<usize>, String)> = self
                    .selections
                    .iter()
                    .map(|sel| (sel.start..sel.end, new_text.to_string()))
                    .collect();
                edits.sort_by_key(|(range, _)| range.start);
                // One keystroke across several cursors is one batch, committed
                // with the intent of the keystroke so a run of them coalesces
                // into one undo just like single-cursor typing.
                let intent =
                    requested_intent.unwrap_or_else(|| self.typing_intent(&edits, new_text));
                self.undo_manager.begin_transaction_with(intent);
                self.undo_manager.set_pending_intent(intent);
                self.replace_text_in_ranges(&edits, window, cx);
                self.undo_manager.commit_transaction();
            } else {
                if range_utf16.is_some() {
                    self.selections.remove_all_but_active();
                }
                if let Some(intent) = requested_intent {
                    self.undo_manager.set_pending_intent(intent);
                }
                let typed_dollar = (new_text == "$"
                    && range.is_empty()
                    && self.mode.language_name() == "kotlin"
                    && M::editing_syntax_context(self, range.start) == crate::input::SyntaxContext::String)
                    .then_some(range.start);
                if let Some(text) = self.surround_target(&range, new_text) {
                    // The selection stays on what it was, now between the
                    // delimiters, facing the same way.
                    let reversed = self.active_selection().reversed;
                    self.replace_text_in_ranges(&[(range.clone(), text.clone())], window, cx);
                    let open = new_text.len();
                    let close = text.chars().last().map_or(0, char::len_utf8);
                    self.set_selection(range.start + open, range.start + text.len() - close);
                    self.active_selection_mut().reversed = reversed;
                    self.update_preferred_column();
                    self.undo_manager.record_selections(
                        vec![selection_before],
                        self.selections.iter().copied().collect(),
                    );
                } else if let Some((fix, text, at)) = self
                    .java_brace_completes_statement(&range, new_text)
                    .or_else(|| self.java_text_block_edit(&range, new_text))
                    .or_else(|| self.kotlin_nested_lambda_brace(&range, new_text))
                {
                    // Junction: `if (x|)` + `{` completes the statement, a
                    // third `"` opens a text block.
                    self.replace_text_in_ranges(&[(fix.clone(), text)], window, cx);
                    self.set_cursor_to(fix.start + at);
                    self.update_preferred_column();
                    self.undo_manager.record_selections(
                        vec![selection_before],
                        self.selections.iter().copied().collect(),
                    );
                } else if let Some(edit) = self.typed_edit(&range, new_text) {
                    let start = range.start.saturating_sub(edit.before);
                    let end = (range.end + edit.replaces).min(self.text.len());
                    self.replace_text_in_ranges(&[(start..end, edit.text.clone())], window, cx);
                    self.set_cursor_to(start + edit.caret.min(edit.text.len()));
                    self.update_preferred_column();
                    self.undo_manager.record_selections(
                        vec![selection_before],
                        self.selections.iter().copied().collect(),
                    );
                } else if let Some((open_len, closer)) = self.auto_close_target(&range, new_text) {
                    // One edit keeps the pair atomic even at undo coalescing limits.
                    let replacement = format!("{new_text}{closer}");
                    self.replace_text_in_ranges(&[(range.clone(), replacement)], window, cx);
                    let cursor = range.start + new_text.len();
                    self.mode.track_auto_closed_pair(
                        cursor - open_len..cursor,
                        cursor..cursor + closer.len(),
                    );
                    self.undo_manager
                        .record_auto_closed_pairs_after(self.mode.auto_closed_pairs().clone());
                    self.set_cursor_to(cursor);
                    self.update_preferred_column();
                    self.undo_manager.record_selections(
                        vec![selection_before],
                        self.selections.iter().copied().collect(),
                    );
                } else {
                    self.replace_text_in_ranges(
                        &[(range.clone(), new_text.to_string())],
                        window,
                        cx,
                    );
                }
                self.kotlin_typed_dollar = typed_dollar;
            }
            if ends_composition {
                self.undo_manager.commit_transaction();
            }
            if !ends_composition && !self.silent_replace_text && !self.replaying_history {
                // A wrapped switch rule's `{` stays where it was typed.
                if !self.wrap_java_case_rule(new_text, window, cx) {
                    self.reindent_typed_line(new_text, window, cx);
                }
                if let Some(at) = val_at {
                    self.insert_kotlin_val(at, window, cx);
                }
            }

            if !self.silent_replace_text {
                M::on_text_typed(self, &range, new_text, window, cx);
            }
            return;
        }

        // Single-line path
        let old_text = self.text.clone();
        self.mode.adjust_auto_closed_pair(&range, new_text.len());
        self.text.replace(range.clone(), new_text);

        let mut new_offset = (range.start + new_text.len()).min(self.text.len());

        // True if the mask has changed the text, e.g. regrouping the
        // separators or completing a leading dot.
        let mut mask_changed = false;

        if self.is_single_line() {
            let pending_text = self.text.to_string();
            // Check if the new text is valid.
            //
            // Only reject the edit if the old text was valid, to avoid
            // trapping a pre-existing invalid text (e.g. a `default_value`
            // that does not conform), the user can still edit to fix it.
            if !self.replaying_history
                && !self.validated_token_edit
                && !self.is_valid_input(&pending_text, cx)
                && self.is_valid_input(&old_text.to_string(), cx)
            {
                self.text = old_text;
                return;
            }

            if !self.replaying_history && !self.mask_pattern.is_none() {
                let mask_text = self.mask_pattern.mask(&pending_text);
                mask_changed = mask_text.as_str() != pending_text;
                self.text = Rope::from(mask_text.as_str());
                let new_text_len =
                    (new_text.len() + mask_text.len()).saturating_sub(pending_text.len());
                new_offset = (range.start + new_text_len).min(mask_text.len());
            }
        }

        if mask_changed {
            // Masking rewrites the whole document, so ranges recorded against
            // the old text no longer point at anything.
            M::reset_annotations(self);
        } else {
            M::adjust_annotations(self, &range, new_text.len());
        }
        if mask_changed {
            // A segment-based history entry no longer matches the masked
            // document, record a whole-document change instead, so that
            // undo/redo can restore the text exactly.
            self.push_history(
                &old_text,
                &(0..old_text.len()),
                &self.text.to_string(),
                Some(EditIntent::Atomic),
                selection_before,
                Some((new_offset..new_offset).into()),
            );
        } else {
            self.push_history(
                &old_text,
                &range,
                &new_text,
                requested_intent,
                selection_before,
                None,
            );
        }
        if let Some(diagnostics) = self.mode.diagnostics_mut() {
            diagnostics.reset(&self.text)
        }
        // Adjust folds before updating wrap map: remove overlapping folds and shift others
        self.display_map
            .adjust_folds_for_edit(&old_text, &range, new_text);
        self.display_map
            .on_text_changed(&self.text, &range, &Rope::from(new_text), cx);

        self.mode.update_highlighter::<M>(
            super::mode::HighlighterUpdate {
                selected_range: &range,
                old_text: &old_text,
                new_text: &self.text,
                change_text: &new_text,
                force: true,
            },
            window,
            cx,
        );

        self.update_fold_candidates_incremental(&range, new_text);
        M::refresh_language_features(self, window, cx);
        self.set_cursor_to(new_offset);
        self.ime_marked_range.take();
        // A commit ends the IME composition: macOS delivers `insertText:` for
        // the confirmed candidate without a following `unmarkText`, so close
        // the transaction here. Leaving it open would keep merging every later
        // edit into the same change, which then carries the text and selection
        // of the first composition.
        if ends_composition {
            self.undo_manager
                .record_selections(vec![selection_before], vec![*self.active_selection()]);
            self.undo_manager.commit_transaction();
        }
        self.update_preferred_column();
        self.update_search(cx);
        self.dismiss_touch_selection(cx);
        if self.is_multi_line() {
            self.mode.update_auto_grow(&self.display_map);
        }
        if !self.silent_replace_text {
            M::on_text_typed(self, &range, &new_text, window, cx);
        }
        if self.emit_events {
            cx.emit(InputEvent::Change);
        }
        cx.notify();
    }

    /// Mark text is the IME temporary insert on typing.
    fn replace_and_mark_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        new_selected_range_utf16: Option<Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let requested_intent = self.undo_manager.take_pending_intent();
        if !self.is_editable() {
            self.reject_readonly_edit(cx);
            return;
        }
        let selection_before = *self.active_selection();

        let starts_composition = self.ime_marked_range.is_none();
        if starts_composition {
            // Even a canceled preedit separates the typing gestures on either
            // side; its no-op transaction must not reconnect those gestures.
            self.undo_manager.break_transaction_coalescing();
            self.undo_manager.begin_transaction();
        }

        // Collapse any extra cursors so we never leave stale secondary cursors behind.
        self.selections.remove_all_but_active();

        M::reset_language_features(self);

        // See the same NOTE in `replace_text_in_range`.
        let new_text = if self.replaying_history {
            Cow::Borrowed(new_text)
        } else {
            self.normalize_input(new_text)
        };
        let new_text: &str = &new_text;

        let range = range_utf16
            .as_ref()
            .map(|range_utf16| self.range_from_utf16(range_utf16))
            .or(self.ime_marked_range.map(|range| {
                let range = self.range_to_utf16(&(range.start..range.end));
                self.range_from_utf16(&range)
            }))
            .unwrap_or(self.selected_range());
        let range = self.normalize_token_range(range);

        let auto_closed_pairs_before = self.mode.auto_closed_pairs().clone();
        let old_text = self.text.clone();
        self.mode.adjust_auto_closed_pair(&range, new_text.len());
        self.text.replace(range.clone(), new_text);

        if self.is_single_line() {
            let pending_text = self.text.to_string();
            // See the same NOTE in `replace_text_in_range`.
            if !self.replaying_history
                && !self.validated_token_edit
                && !self.is_valid_input(&pending_text, cx)
                && self.is_valid_input(&old_text.to_string(), cx)
            {
                self.text = old_text;
                if starts_composition {
                    self.undo_manager.commit_transaction();
                }
                return;
            }
        }

        M::adjust_annotations(self, &range, new_text.len());
        if let Some(diagnostics) = self.mode.diagnostics_mut() {
            diagnostics.reset(&self.text)
        }
        // Adjust folds before updating wrap map: remove overlapping folds and shift others
        self.display_map
            .adjust_folds_for_edit(&old_text, &range, new_text);
        self.display_map
            .on_text_changed(&self.text, &range, &Rope::from(new_text), cx);

        self.mode.update_highlighter::<M>(
            super::mode::HighlighterUpdate {
                selected_range: &range,
                old_text: &old_text,
                new_text: &self.text,
                change_text: &new_text,
                force: true,
            },
            window,
            cx,
        );

        self.update_fold_candidates_incremental(&range, new_text);
        M::refresh_language_features(self, window, cx);
        if new_text.is_empty() {
            // Cancel selection, when cancel IME input.
            self.set_cursor_to(range.start);
            self.ime_marked_range = None;
        } else {
            self.ime_marked_range = Some((range.start..range.start + new_text.len()).into());
            let new_range = new_selected_range_utf16
                .as_ref()
                .map(|range_utf16| {
                    let new_text = Rope::from(new_text);
                    range.start + new_text.offset_utf16_to_offset(range_utf16.start)
                        ..range.start + new_text.offset_utf16_to_offset(range_utf16.end)
                })
                .unwrap_or_else(|| range.start + new_text.len()..range.start + new_text.len());
            self.set_selection(new_range.start, new_range.end);
        }
        if self.is_multi_line() {
            self.mode.update_auto_grow(&self.display_map);
        }
        if self.push_history(
            &old_text,
            &range,
            new_text,
            requested_intent,
            selection_before,
            Some(*self.active_selection()),
        ) {
            self.undo_manager
                .record_selections(vec![selection_before], vec![*self.active_selection()]);
            self.undo_manager.record_auto_closed_pairs(
                auto_closed_pairs_before,
                self.mode.auto_closed_pairs().clone(),
            );
        }
        if new_text.is_empty() {
            self.undo_manager.commit_transaction();
        }
        cx.notify();
    }

    /// Used to position IME candidates.
    fn bounds_for_range(
        &mut self,
        range_utf16: Range<usize>,
        bounds: Bounds<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let last_layout = self.last_layout.as_ref()?;
        let line_height = last_layout.line_height;
        let line_number_width = last_layout.line_number_width;
        let range = self.range_from_utf16(&range_utf16);

        let mut start_origin = None;
        let mut end_origin = None;
        let line_number_origin = point(line_number_width, px(0.));
        let mut y_offset = last_layout.visible_top;

        for (vi, line) in last_layout.lines.iter().enumerate() {
            if start_origin.is_some() && end_origin.is_some() {
                break;
            }

            let index_offset = last_layout.visible_line_byte_offsets[vi];

            if start_origin.is_none() {
                if let Some(p) = line.position_for_index(
                    range.start.saturating_sub(index_offset),
                    last_layout,
                    false,
                ) {
                    start_origin = Some(p + point(px(0.), y_offset));
                }
            }

            if end_origin.is_none() {
                if let Some(p) = line.position_for_index(
                    range.end.saturating_sub(index_offset),
                    last_layout,
                    false,
                ) {
                    end_origin = Some(p + point(px(0.), y_offset));
                }
            }

            y_offset += line.size(line_height).height;
        }

        let start_origin = start_origin.or_else(|| {
            let offset = self.last_cursor.or(Some(self.cursor()))?;
            let (_, _, origin) = self.line_and_position_for_offset(offset);
            origin.map(|origin| origin - line_number_origin)
        })?;
        let mut end_origin = end_origin.unwrap_or(start_origin);
        // Ensure at same line.
        end_origin.y = start_origin.y;

        Some(Bounds::from_corners(
            bounds.origin + line_number_origin + start_origin,
            // + line_height for show IME panel under the cursor line.
            bounds.origin + line_number_origin + point(end_origin.x, end_origin.y + line_height),
        ))
    }

    fn character_index_for_point(
        &mut self,
        point: gpui::Point<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        let last_layout = self.last_layout.as_ref()?;
        let line_point = self.last_bounds?.localize(&point)?;

        for (vi, line) in last_layout.lines.iter().enumerate() {
            let offset = last_layout.visible_line_byte_offsets[vi];
            if let Some(utf8_index) = line.index_for_position(line_point, last_layout) {
                return Some(self.offset_to_utf16(offset + utf8_index));
            }
        }

        None
    }
}

impl<M: InputModeKind> Focusable for InputBaseState<M> {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl<M: InputModeKind> Render for InputBaseState<M> {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Before anything reads it: the element resolves this style during
        // layout and paint, and both happen after this call in the same frame.
        self.editor_style = self
            .projected_editor_style
            .resolved(&crate::Theme::global(cx).tokens);
        let entity = cx.entity();
        if self._pending_update {
            self.mode.update_highlighter::<M>(
                super::mode::HighlighterUpdate {
                    selected_range: &(0..0),
                    old_text: &self.text,
                    new_text: &self.text,
                    change_text: "",
                    force: false,
                },
                window,
                cx,
            );

            self.update_fold_candidates();
            M::refresh_language_features(self, window, cx);
            self._pending_update = false;
        }

        let element = div()
            .id("input-state")
            .key_context(CONTEXT)
            .track_focus(&self.focus_handle)
            .when(self.is_editable(), |this| {
                this.on_action(window.listener_for(&entity, InputBaseState::backspace))
                    .on_action(window.listener_for(&entity, InputBaseState::delete))
                    .on_action(
                        window.listener_for(&entity, InputBaseState::delete_to_beginning_of_line),
                    )
                    .on_action(window.listener_for(&entity, InputBaseState::delete_to_end_of_line))
                    .on_action(window.listener_for(&entity, InputBaseState::delete_previous_word))
                    .on_action(window.listener_for(&entity, InputBaseState::delete_next_word))
                    .on_action(window.listener_for(&entity, InputBaseState::enter))
                    .on_action(window.listener_for(&entity, InputBaseState::escape))
                    .on_action(window.listener_for(&entity, InputBaseState::paste))
                    .on_action(window.listener_for(&entity, InputBaseState::cut))
                    .on_action(window.listener_for(&entity, InputBaseState::undo))
                    .on_action(window.listener_for(&entity, InputBaseState::redo))
                    .when(self.is_multi_line(), |this| {
                        this.on_action(window.listener_for(&entity, InputBaseState::indent_inline))
                            .on_action(window.listener_for(&entity, InputBaseState::outdent_inline))
                            .on_action(window.listener_for(&entity, InputBaseState::indent_block))
                            .on_action(window.listener_for(&entity, InputBaseState::outdent_block))
                    })
            })
            .on_action(window.listener_for(&entity, InputBaseState::left))
            .on_action(window.listener_for(&entity, InputBaseState::right))
            .on_action(window.listener_for(&entity, InputBaseState::select_left))
            .on_action(window.listener_for(&entity, InputBaseState::select_right))
            .when(self.is_multi_line(), |this| {
                this.on_action(window.listener_for(&entity, InputBaseState::up))
                    .on_action(window.listener_for(&entity, InputBaseState::down))
                    .on_action(window.listener_for(&entity, InputBaseState::select_up))
                    .on_action(window.listener_for(&entity, InputBaseState::select_down))
                    .on_action(window.listener_for(&entity, InputBaseState::page_up))
                    .on_action(window.listener_for(&entity, InputBaseState::page_down))
                    .on_action(window.listener_for(&entity, InputBaseState::select_page_up))
                    .on_action(window.listener_for(&entity, InputBaseState::select_page_down))
                    .on_action(window.listener_for(&entity, InputBaseState::add_cursor_above))
                    .on_action(window.listener_for(&entity, InputBaseState::add_cursor_below))
            })
            .on_action(window.listener_for(&entity, InputBaseState::on_action_select_all))
            .on_action(window.listener_for(&entity, InputBaseState::select_to_start_of_line))
            .on_action(window.listener_for(&entity, InputBaseState::select_to_end_of_line))
            .on_action(window.listener_for(&entity, InputBaseState::select_to_previous_word))
            .on_action(window.listener_for(&entity, InputBaseState::select_to_next_word))
            .on_action(window.listener_for(&entity, InputBaseState::home))
            .on_action(window.listener_for(&entity, InputBaseState::end))
            .on_action(window.listener_for(&entity, InputBaseState::move_to_start))
            .on_action(window.listener_for(&entity, InputBaseState::move_to_end))
            .on_action(window.listener_for(&entity, InputBaseState::move_to_previous_word))
            .on_action(window.listener_for(&entity, InputBaseState::move_to_next_word))
            .on_action(window.listener_for(&entity, InputBaseState::select_to_start))
            .on_action(window.listener_for(&entity, InputBaseState::select_to_end))
            .on_action(window.listener_for(&entity, InputBaseState::show_character_palette))
            .on_action({
                let entity = entity.clone();
                move |_: &ActivateToken, window, cx| {
                    let state = entity.read(cx);
                    let activation = state
                        .token_spans()
                        .iter()
                        .find(|span| span.range() == state.selected_range())
                        .and_then(|span| {
                            state.range_to_bounds(&span.range()).and_then(|bounds| {
                                state.token_activation(
                                    span.range().start,
                                    bounds,
                                    gpui::ClickEvent::Keyboard(gpui::KeyboardClickEvent {
                                        bounds,
                                        ..Default::default()
                                    }),
                                )
                            })
                        });
                    if let Some((listener, event)) = activation {
                        listener(&event, window, cx);
                    }
                }
            })
            .on_action(window.listener_for(&entity, InputBaseState::copy))
            .on_action(window.listener_for(&entity, InputBaseState::on_action_search))
            .on_action(window.listener_for(&entity, InputBaseState::on_action_replace))
            .on_mouse_down(
                MouseButton::Left,
                window.listener_for(&entity, InputBaseState::on_mouse_down),
            )
            .on_mouse_down(
                MouseButton::Right,
                window.listener_for(&entity, InputBaseState::on_mouse_down),
            )
            .on_mouse_up(
                MouseButton::Left,
                window.listener_for(&entity, InputBaseState::on_mouse_up),
            )
            .on_mouse_up(
                MouseButton::Right,
                window.listener_for(&entity, InputBaseState::on_mouse_up),
            )
            .on_mouse_move(window.listener_for(&entity, InputBaseState::on_mouse_move))
            .on_scroll_wheel(window.listener_for(&entity, InputBaseState::on_scroll_wheel))
            .when(self.is_multi_line() && !self.disabled, |this| {
                this.on_modifiers_changed(cx.listener(|_, _, _, cx| cx.notify()))
            })
            .when(!self.disabled, |this| {
                if self.is_multi_line() && window.modifiers().alt {
                    this.cursor_crosshair()
                } else {
                    this.cursor_text()
                }
            })
            .flex_1()
            // A single line fills the frame and sits at its vertical center,
            // so the frame needs no layout of its own to hold it. It is never
            // shorter than its line, though: this root clips (overflow-x
            // hidden clips both axes), and a frame whose padding leaves less
            // than a line, like Component's Input, would cut off descenders.
            .map(|this| {
                if self.is_multi_line() {
                    this.h_full()
                } else {
                    this.min_h_full().flex().items_center()
                }
            })
            .flex_grow_1()
            .overflow_x_hidden()
            .when(self.is_multi_line(), |this| {
                this.pt(self.editor_paddings.top)
                    .pr(self.editor_paddings.right)
                    .pb(self.editor_paddings.bottom)
                    .pl(self.editor_paddings.left)
            })
            .child(TextElement::new(entity.clone()).placeholder(self.placeholder.clone()))
            .when(self.shows_scrollbar(), |this| {
                this.child(EditorScrollbar::new(entity.clone()))
            });

        // Actions only one mode handles are registered by that mode, where
        // `Self` is concrete enough to name its own entity type.
        M::register_actions(element, &entity, window)
    }
}

/// Junction: IntelliJ's `SelectionQuotingTypedHandler`: typing a quote or
/// an opening bracket over `selected` wraps it, swapping the delimiters it
/// already has for the typed ones. `None` when the typed text replaces the
/// selection as usual (not a delimiter, or `<` over a comparison operator).
pub(super) fn surround_selection_text(selected: &str, typed: &str) -> Option<String> {
    fn is_quote(c: char) -> bool {
        matches!(c, '"' | '\'' | '`')
    }
    fn is_bracket(c: char) -> bool {
        matches!(c, '(' | '{' | '[' | '<')
    }
    fn matching(c: char) -> char {
        match c {
            '(' => ')',
            '{' => '}',
            '[' => ']',
            '<' => '>',
            c => c,
        }
    }
    let mut chars = typed.chars();
    let (Some(c), None) = (chars.next(), chars.next()) else {
        return None;
    };
    if selected.is_empty() || !(is_quote(c) || is_bracket(c)) {
        return None;
    }
    if c == '<' && selected.chars().count() <= 3 && selected.chars().all(|x| matches!(x, '<' | '>' | '=' | '!')) {
        return None;
    }
    let mut inner = selected;
    if let (Some(first), Some(last)) = (selected.chars().next(), selected.chars().last())
        && selected.chars().count() > 1
        && ((is_bracket(first) && is_bracket(c)) || (is_quote(first) && is_quote(c)))
        && last == matching(first)
        && (is_quote(first) || first != c)
        && selected[first.len_utf8()..].find(last).map(|i| i + first.len_utf8()) == Some(selected.len() - last.len_utf8())
    {
        inner = &selected[first.len_utf8()..selected.len() - last.len_utf8()];
    }
    Some(format!("{c}{inner}{}", matching(c)))
}

/// Junction: the text last copied by Copy or Cut with nothing selected
/// (whole lines), so pasting that same text goes in above the caret's line.
static LINE_COPY: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

#[cfg(test)]
mod tests {
    use super::*;

    #[gpui::test]
    fn test_multicursor_unicode_completion_uses_post_edit_start(cx: &mut TestAppContext) {
        use crate::input::{CompletionProvider, EditorState};
        use gpui::Task;
        use lsp_types::{CompletionContext, CompletionResponse};
        use std::cell::RefCell;

        #[derive(Default)]
        struct Provider {
            starts: RefCell<Vec<usize>>,
            queries: RefCell<Vec<(usize, String)>>,
        }

        impl CompletionProvider for Provider {
            fn is_completion_trigger(&self, offset: usize, _: &str, _: &mut App) -> bool {
                self.starts.borrow_mut().push(offset);
                true
            }

            fn completions(
                &self,
                _: &Rope,
                offset: usize,
                trigger: CompletionContext,
                _: &mut Window,
                _: &mut App,
            ) -> Task<anyhow::Result<CompletionResponse>> {
                self.queries
                    .borrow_mut()
                    .push((offset, trigger.trigger_character.unwrap()));
                Task::ready(Ok(CompletionResponse::Array(vec![])))
            }
        }

        cx.update(crate::init);
        let mut editor = None;
        let window = cx.open_window(size(px(400.), px(100.)), |window, cx| {
            editor = Some(cx.new(|cx| EditorState::new(window, cx).default_value("aa")));
            gpui::EmptyView
        });
        let editor = editor.unwrap();
        let provider = Rc::new(Provider::default());
        window
            .update(cx, |_, window, cx| {
                editor.update(cx, |state, cx| {
                    state.extras.lsp.completion_provider = Some(provider.clone());
                    state
                        .extras
                        .context_menu_content
                        .completion
                        .trigger_start_offset = Some(0);
                    state.extras.context_menu_content.completion.query = "aa".into();
                    state.set_cursor_to(1);
                    state.add_cursor_at(0, cx);

                    state.replace_text_in_range(None, "中", window, cx);

                    assert_eq!(state.value(), "中a中a");
                    assert_eq!(provider.starts.borrow().as_slice(), &[4]);
                    assert_eq!(provider.queries.borrow().as_slice(), &[(7, "中".into())]);
                });
            })
            .unwrap();
    }

    #[gpui::test]
    fn test_inline_token_wrap_and_size_refresh(cx: &mut TestAppContext) {
        use crate::input::{InlineToken, InlineTokenPresentation};
        let width = Rc::new(Cell::new(4000.));
        let render_width = width.clone();
        let view = InputView::build_textarea(cx, |state| state.rows(4).default_value("@a@b"));
        view.window_handle
            .update(cx, |_, window, cx| {
                view.input.update(cx, |state, cx| {
                    state
                        .replace_range_with_token(0..2, InlineToken::new("a", "@a"), window, cx)
                        .unwrap();
                    state
                        .replace_range_with_token(2..4, InlineToken::new("b", "@b"), window, cx)
                        .unwrap();
                    state.set_token_presentation(
                        InlineTokenPresentation::default()
                            .token(move |_, _, _| div().w(px(render_width.get()))),
                    );
                });
            })
            .unwrap();
        let mut visual = VisualTestContext::from_window(view.window_handle.into(), cx);
        visual.update(|window, cx| window.draw(cx).clear(cx));
        view.input.read_with(&visual, |state, _| {
            assert_eq!(state.display_map.wrap_row_count(), 2);
            let first = state.range_to_bounds(&(0..2)).unwrap();
            let second = state.range_to_bounds(&(2..4)).unwrap();
            assert!(second.origin.y > first.origin.y);
            assert_eq!(
                state.last_layout.as_ref().unwrap().lines[0].wrapped_lines[0].len,
                2
            );
        });
        width.set(100.);
        view.input.update(&mut visual, |_, cx| cx.notify());
        visual.update(|window, cx| window.draw(cx).clear(cx));
        view.input.read_with(&visual, |state, _| {
            assert_eq!(state.display_map.wrap_row_count(), 1)
        });
    }

    #[gpui::test]
    fn test_inline_token_geometry_and_reentrant_activation(cx: &mut TestAppContext) {
        use crate::input::{InlineToken, InlineTokenPresentation};
        let view = InputView::build(cx, |state| state.default_value("before @alice after"));
        let target = view.input.clone();
        view.window_handle
            .update(cx, |_, window, cx| {
                view.input.update(cx, |state, cx| {
                    state
                        .replace_range_with_token(
                            7..13,
                            InlineToken::new("a", "@alice"),
                            window,
                            cx,
                        )
                        .unwrap();
                    state.set_token_presentation(
                        InlineTokenPresentation::default()
                            .token(|_, _, _| div().w(px(100.)).h(px(20.)))
                            .on_token_click(move |_, window, cx| {
                                target.update(cx, |state, cx| {
                                    state.set_value("activated", window, cx)
                                })
                            }),
                    );
                    state.focus(window, cx);
                    state.set_selected_range(7..13, cx);
                });
            })
            .unwrap();
        let mut visual = VisualTestContext::from_window(view.window_handle.into(), cx);
        visual.update(|window, cx| window.draw(cx).clear(cx));
        visual.update(|window, cx| {
            let state = view.input.read(cx);
            let bounds = state.range_to_bounds(&(7..13)).unwrap();
            assert!((bounds.size.width - px(100.)).abs() < px(1.), "{bounds:?}");
            let (left, _) = state.index_for_mouse_position(bounds.origin + point(px(10.), px(5.)));
            let (right, _) = state.index_for_mouse_position(bounds.origin + point(px(90.), px(5.)));
            assert_eq!((left, right), (7, 13));
            window.dispatch_action(Box::new(ActivateToken), cx);
        });
        visual.run_until_parked();
        view.input.read_with(&visual, |state, _| {
            assert_eq!(state.value().as_ref(), "activated")
        });
    }

    #[gpui::test]
    fn test_inline_token_click_selects_it(cx: &mut TestAppContext) {
        use crate::input::InlineToken;
        cx.update(crate::init);
        let view = InputView::build(cx, |state| state.default_value("before @alice after"));
        view.window_handle
            .update(cx, |_, window, cx| {
                view.input.update(cx, |state, cx| {
                    state
                        .replace_range_with_token(
                            7..13,
                            InlineToken::new("a", "@alice"),
                            window,
                            cx,
                        )
                        .unwrap();
                    state.set_selected_range(0..0, cx);
                });
            })
            .unwrap();
        let mut visual = VisualTestContext::from_window(view.window_handle.into(), cx);
        visual.update(|window, cx| window.draw(cx).clear(cx));
        let bounds = view
            .input
            .read_with(&visual, |state, _| state.range_to_bounds(&(7..13)).unwrap());
        visual.simulate_click(bounds.center(), gpui::Modifiers::default());
        visual.run_until_parked();
        view.input.read_with(&visual, |state, _| {
            assert_eq!(state.selected_range(), 7..13, "a click selects the token");
        });
    }

    #[gpui::test]
    fn test_inline_token_hover_reports_presence_without_selecting(cx: &mut TestAppContext) {
        use crate::input::{InlineToken, InlineTokenPresentation};
        use gpui::{Bounds, point, px, size};
        cx.update(crate::init);
        let view = InputView::build(cx, |state| state.default_value("before @alice after"));
        let bounds = Bounds::new(point(px(10.), px(20.)), size(px(100.), px(20.)));
        view.window_handle
            .update(cx, |_, window, cx| {
                view.input.update(cx, |state, cx| {
                    state
                        .replace_range_with_token(
                            7..13,
                            InlineToken::new("a", "@alice"),
                            window,
                            cx,
                        )
                        .unwrap();
                    state.set_token_presentation(
                        InlineTokenPresentation::default().on_token_hover(|_, _, _| {}),
                    );
                    state.set_selected_range(0..0, cx);
                });
            })
            .unwrap();
        view.window_handle
            .update(cx, |_, _, cx| {
                view.input.update(cx, |state, _| {
                    let (_, entered) = state
                        .token_hover(7, bounds, true, None)
                        .expect("hover enters an enabled token");
                    assert!(entered.is_hovered());
                    assert_eq!(entered.token().id().as_ref(), "a");
                    assert_eq!(entered.range(), 7..13);
                    assert_eq!(entered.bounds(), bounds);
                    let (_, left) = state
                        .token_hover(7, bounds, false, None)
                        .expect("hover leaves the same token");
                    assert!(!left.is_hovered());
                    assert_eq!(state.selected_range(), 0..0, "hover never selects");
                    assert!(state.token_hover(99, bounds, true, None).is_none());
                });
            })
            .unwrap();

        // Disabled tokens suppress hover, matching click; readonly allows it.
        view.window_handle
            .update(cx, |_, _, cx| {
                view.input.update(cx, |state, cx| {
                    state.set_disabled(true, cx);
                });
            })
            .unwrap();
        view.window_handle
            .update(cx, |_, _, cx| {
                view.input.update(cx, |state, _| {
                    assert!(state.token_hover(7, bounds, true, None).is_none())
                })
            })
            .unwrap();
        view.window_handle
            .update(cx, |_, _, cx| {
                view.input.update(cx, |state, cx| {
                    state.set_disabled(false, cx);
                    state.set_readonly(true, cx);
                });
            })
            .unwrap();
        view.window_handle
            .update(cx, |_, _, cx| {
                view.input.update(cx, |state, _| {
                    assert!(state.token_hover(7, bounds, true, None).is_some())
                })
            })
            .unwrap();

        // Without a hover listener there is no hover activation.
        view.window_handle
            .update(cx, |_, _, cx| {
                view.input.update(cx, |state, _| {
                    state.set_token_presentation(InlineTokenPresentation::default());
                });
            })
            .unwrap();
        view.window_handle
            .update(cx, |_, _, cx| {
                view.input.update(cx, |state, _| {
                    assert!(state.token_hover(7, bounds, true, None).is_none())
                })
            })
            .unwrap();
    }

    #[gpui::test]
    fn test_inline_token_hover_exit_delivered_when_token_removed(cx: &mut TestAppContext) {
        use crate::input::{InlineToken, InlineTokenPresentation};
        use std::cell::RefCell;
        use std::rc::Rc;
        cx.update(crate::init);
        let view = InputView::build(cx, |state| state.default_value("before @alice after"));
        let events: Rc<RefCell<Vec<(SharedString, bool)>>> = Rc::new(RefCell::new(Vec::new()));
        let sink = events.clone();
        view.window_handle
            .update(cx, |_, window, cx| {
                view.input.update(cx, |state, cx| {
                    state
                        .replace_range_with_token(
                            7..13,
                            InlineToken::new("a", "@alice"),
                            window,
                            cx,
                        )
                        .unwrap();
                    state.set_token_presentation(
                        InlineTokenPresentation::default()
                            .token(|_, _, _| div().w(px(100.)).h(px(20.)))
                            .on_token_hover(move |event, _, _| {
                                sink.borrow_mut()
                                    .push((event.token().id().clone(), event.is_hovered()));
                            }),
                    );
                });
            })
            .unwrap();
        let mut visual = VisualTestContext::from_window(view.window_handle.into(), cx);
        visual.update(|window, cx| window.draw(cx).clear(cx));
        let known_bounds = view.input.read_with(&visual, |state, _| {
            state
                .token_bounds
                .get(&7)
                .copied()
                .expect("placed token bounds")
        });
        visual.simulate_mouse_move(known_bounds.center(), None, gpui::Modifiers::default());
        visual.run_until_parked();
        visual.update(|window, cx| window.draw(cx).clear(cx));
        assert_eq!(events.borrow().as_slice(), &[("a".into(), true)]);

        // Remove the token while the pointer is still over its stale row: the
        // exit must fire even though the token element that owns the hover
        // mask is gone.
        view.window_handle
            .update(cx, |_, window, cx| {
                view.input
                    .update(cx, |state, cx| state.set_value("no tokens", window, cx));
            })
            .unwrap();
        visual.run_until_parked();
        visual.update(|window, cx| window.draw(cx).clear(cx));
        assert_eq!(
            events.borrow().as_slice(),
            &[("a".into(), true), ("a".into(), false)]
        );
    }

    #[gpui::test]
    fn test_inline_token_hover_bounds_stay_single_row_at_wrap_boundary(cx: &mut TestAppContext) {
        use crate::input::{InlineToken, InlineTokenPresentation};
        cx.update(crate::init);
        let view = InputView::build_textarea(cx, |state| {
            state
                .rows(4)
                .default_value("aaaa bbbb cccc dddd @alice eeee ffff")
        });
        view.window_handle
            .update(cx, |_, window, cx| {
                view.input.update(cx, |state, cx| {
                    state
                        .replace_range_with_token(
                            20..26,
                            InlineToken::new("a", "@alice"),
                            window,
                            cx,
                        )
                        .unwrap();
                    state.set_token_presentation(
                        InlineTokenPresentation::default()
                            .token(|_, _, _| div().w(px(60.)).h(px(20.))),
                    );
                });
            })
            .unwrap();
        let mut visual = VisualTestContext::from_window(view.window_handle.into(), cx);
        visual.update(|window, cx| window.draw(cx).clear(cx));
        let (placed, ranged, line_height) = view.input.read_with(&visual, |state, _| {
            (
                state
                    .token_bounds
                    .get(&20)
                    .copied()
                    .expect("placed token bounds"),
                state.range_to_bounds(&(20..26)),
                state.last_layout.as_ref().unwrap().line_height,
            )
        });
        // The laid-out element always occupies exactly one row of height, even
        // when the range-extent path resolves the same end boundary onto the
        // next visual row at a soft-wrap edge.
        assert!(placed.size.height <= line_height + px(1.), "{placed:?}");
        assert!(
            placed.size.width <= px(61.) && placed.size.width > px(0.),
            "{placed:?}"
        );
        if let Some(ranged) = ranged {
            assert!(
                ranged.size.height >= placed.size.height - px(1.),
                "{ranged:?} vs {placed:?}"
            );
        }
    }

    #[gpui::test]
    fn test_inline_token_hover_same_offset_replacement_exits_predecessor(cx: &mut TestAppContext) {
        use crate::input::{InlineToken, InlineTokenPresentation};
        use std::{cell::RefCell, rc::Rc};
        cx.update(crate::init);
        let view = InputView::build(cx, |state| state.default_value("@alice!"));
        let events = Rc::new(RefCell::new(Vec::new()));
        let sink = events.clone();
        view.window_handle
            .update(cx, |_, window, cx| {
                view.input.update(cx, |state, cx| {
                    state
                        .replace_range_with_token(0..6, InlineToken::new("a", "@alice"), window, cx)
                        .unwrap();
                    state.set_token_presentation(
                        InlineTokenPresentation::default()
                            .token(|_, _, _| div().w(px(100.)).h(px(20.)))
                            .on_token_hover(move |event, _, _| {
                                sink.borrow_mut()
                                    .push((event.token().id().clone(), event.is_hovered()));
                            }),
                    );
                });
            })
            .unwrap();
        let mut visual = VisualTestContext::from_window(view.window_handle.into(), cx);
        visual.update(|window, cx| window.draw(cx).clear(cx));
        let bounds = view
            .input
            .read_with(&visual, |state, _| state.token_bounds[&0]);
        visual.simulate_mouse_move(bounds.center(), None, gpui::Modifiers::default());
        visual.run_until_parked();
        visual.update(|window, cx| window.draw(cx).clear(cx));
        assert_eq!(events.borrow().as_slice(), &[("a".into(), true)]);

        view.window_handle
            .update(cx, |_, window, cx| {
                view.input.update(cx, |state, cx| {
                    state
                        .replace_range_with_token(0..6, InlineToken::new("b", "@alice"), window, cx)
                        .unwrap();
                });
            })
            .unwrap();
        visual.run_until_parked();
        visual.update(|window, cx| window.draw(cx).clear(cx));
        visual.simulate_mouse_move(
            bounds.center() + gpui::point(px(1.), px(0.)),
            None,
            gpui::Modifiers::default(),
        );
        visual.run_until_parked();
        visual.update(|window, cx| window.draw(cx).clear(cx));
        assert_eq!(
            events.borrow().as_slice(),
            &[("a".into(), true), ("a".into(), false), ("b".into(), true)]
        );
        // Disabling keeps the token mounted; re-enabling must reset GPUI's
        // retained hover state even with a stationary pointer.
        view.input
            .update(&mut visual, |state, cx| state.set_disabled(true, cx));
        visual.update(|window, cx| window.draw(cx).clear(cx));
        visual.run_until_parked();
        assert_eq!(events.borrow().last(), Some(&("b".into(), false)));
        view.input
            .update(&mut visual, |state, cx| state.set_disabled(false, cx));
        visual.update(|window, cx| window.draw(cx).clear(cx));
        visual.run_until_parked();
        visual.simulate_mouse_move(bounds.center(), None, gpui::Modifiers::default());
        visual.run_until_parked();
        assert_eq!(
            events.borrow().as_slice(),
            &[
                ("a".into(), true),
                ("a".into(), false),
                ("b".into(), true),
                ("b".into(), false),
                ("b".into(), true)
            ]
        );
        visual.simulate_mouse_move(
            bounds.bottom_right() + gpui::point(px(10.), px(10.)),
            None,
            gpui::Modifiers::default(),
        );
        visual.run_until_parked();
        assert_eq!(
            events.borrow().as_slice(),
            &[
                ("a".into(), true),
                ("a".into(), false),
                ("b".into(), true),
                ("b".into(), false),
                ("b".into(), true),
                ("b".into(), false)
            ]
        );
    }

    #[gpui::test]
    fn test_inline_token_hover_older_exit_keeps_newer_snapshot(cx: &mut TestAppContext) {
        use crate::input::{InlineToken, InlineTokenPresentation};
        use gpui::{Bounds, point, px, size};
        cx.update(crate::init);
        let view = InputView::build(cx, |state| state.default_value("@a @b"));
        let bounds = Bounds::new(point(px(10.), px(20.)), size(px(100.), px(20.)));
        view.window_handle
            .update(cx, |_, window, cx| {
                view.input.update(cx, |state, cx| {
                    state
                        .replace_range_with_token(0..2, InlineToken::new("a", "@a"), window, cx)
                        .unwrap();
                    state
                        .replace_range_with_token(3..5, InlineToken::new("b", "@b"), window, cx)
                        .unwrap();
                    state.set_token_presentation(
                        InlineTokenPresentation::default().on_token_hover(|_, _, _| {}),
                    );
                    // The pointer moves A -> B; GPUI dispatches B's enter
                    // before A's exit.
                    state
                        .token_hover(0, bounds, true, None)
                        .expect("hover enters A");
                    state
                        .token_hover(3, bounds, true, None)
                        .expect("hover enters B");
                    let (_, exit_a) = state.token_hover(0, bounds, false, None).expect("A exits");
                    assert!(!exit_a.is_hovered());
                    // B's snapshot must survive A's late exit.
                    assert_eq!(
                        state
                            .hovered_token
                            .as_ref()
                            .expect("B still hovered")
                            .span
                            .token()
                            .id()
                            .as_ref(),
                        "b"
                    );
                    // Removing B afterwards still produces B's reconciled exit.
                    state.set_value("no tokens", window, cx);
                    state.token_bounds.clear();
                    let (listener, exit_b) = state.reconcile_token_hover().expect("B must exit");
                    assert!(!exit_b.is_hovered());
                    assert_eq!(exit_b.token().id().as_ref(), "b");
                    drop(listener);
                });
            })
            .unwrap();
    }

    #[gpui::test]
    fn test_inline_token_hover_late_exit_matches_replaced_token(cx: &mut TestAppContext) {
        use crate::input::{InlineToken, InlineTokenPresentation};
        cx.update(crate::init);
        let view = InputView::build(cx, |state| state.default_value("@a"));
        view.window_handle
            .update(cx, |_, window, cx| {
                view.input.update(cx, |state, cx| {
                    let a = InlineToken::new("a", "@a");
                    let b = InlineToken::new("b", "@a");
                    state
                        .replace_range_with_token(0..2, a.clone(), window, cx)
                        .unwrap();
                    state.set_token_presentation(
                        InlineTokenPresentation::default().on_token_hover(|_, _, _| {}),
                    );
                    let bounds = gpui::Bounds::default();
                    state.token_hover(0, bounds, true, Some(&a)).unwrap();
                    state
                        .replace_range_with_token(0..2, b.clone(), window, cx)
                        .unwrap();
                    state.token_hover(0, bounds, true, Some(&b)).unwrap();
                    let (_, exit_a) = state.token_hover(0, bounds, false, Some(&a)).unwrap();
                    assert_eq!(exit_a.token().id().as_ref(), "a");
                    assert_eq!(state.hovered_token.as_ref().unwrap().span.token(), &b);
                    let (_, exit_b) = state.token_hover(0, bounds, false, Some(&b)).unwrap();
                    assert_eq!(exit_b.token().id().as_ref(), "b");
                    assert!(state.pending_token_hover_exits.is_empty());
                });
            })
            .unwrap();
    }

    #[gpui::test]
    fn test_inline_token_hover_exit_keeps_entry_utf16_after_edit(cx: &mut TestAppContext) {
        use crate::input::{InlineToken, InlineTokenPresentation};
        use gpui::EntityInputHandler as _;
        cx.update(crate::init);
        let view = InputView::build(cx, |state| state.default_value("🙂 @a"));
        view.window_handle
            .update(cx, |_, window, cx| {
                view.input.update(cx, |state, cx| {
                    state
                        .replace_range_with_token(5..7, InlineToken::new("a", "@a"), window, cx)
                        .unwrap();
                    state.set_token_presentation(
                        InlineTokenPresentation::default().on_token_hover(|_, _, _| {}),
                    );
                    let bounds = gpui::Bounds::default();
                    let (_, enter) = state.token_hover(5, bounds, true, None).unwrap();
                    assert_eq!(enter.range_utf16(), (3, 5));
                    state.replace_text_in_range(Some(0..2), "abcd", window, cx);
                    assert_eq!(state.token_spans()[0].range(), 5..7);
                    let (_, exit) = state.token_hover(5, bounds, false, None).unwrap();
                    assert_eq!(exit.range_utf16(), (3, 5));
                });
            })
            .unwrap();
    }

    #[gpui::test]
    fn test_inline_token_hover_callback_edit_preserves_both_exits(cx: &mut TestAppContext) {
        use crate::input::{InlineToken, InlineTokenPresentation};
        cx.update(crate::init);
        let view = InputView::build(cx, |state| state.default_value("@a @b"));
        view.window_handle
            .update(cx, |_, window, cx| {
                view.input.update(cx, |state, cx| {
                    state
                        .replace_range_with_token(0..2, InlineToken::new("a", "@a"), window, cx)
                        .unwrap();
                    state
                        .replace_range_with_token(3..5, InlineToken::new("b", "@b"), window, cx)
                        .unwrap();
                    state.set_token_presentation(
                        InlineTokenPresentation::default().on_token_hover(|_, _, _| {}),
                    );
                    let bounds = gpui::Bounds::default();
                    state.token_hover(0, bounds, true, None).unwrap();
                    state.token_hover(3, bounds, true, None).unwrap();
                    // Model an edit in B's enter callback before A's queued exit.
                    state.set_value("gone", window, cx);
                    let (_, exit_a) = state.token_hover(0, bounds, false, None).unwrap();
                    assert_eq!(exit_a.token().id().as_ref(), "a");
                    let (_, exit_b) = state.reconcile_token_hover().unwrap();
                    assert_eq!(exit_b.token().id().as_ref(), "b");
                    assert!(state.token_hover(0, bounds, false, None).is_none());
                    assert!(state.reconcile_token_hover().is_none());
                });
            })
            .unwrap();
    }

    #[gpui::test]
    fn test_inline_token_edit_history_and_validation(cx: &mut TestAppContext) {
        let view = InputView::build(cx, |state| state.default_value("问 @alice!"));
        view.window_handle
            .update(cx, |_, window, cx| {
                view.input.update(cx, |state, cx| {
                    let token =
                        crate::input::InlineToken::new("alice-1", "@alice").with_label("Alice");
                    state
                        .replace_range_with_token(4..10, token.clone(), window, cx)
                        .unwrap();
                    assert_eq!(state.value().as_ref(), "问 @alice!");
                    assert_eq!(state.tokens()[0].range(), 4..10);
                    assert_eq!(state.next_end_of_word_at(4), 10);
                    assert_eq!(state.previous_start_of_word_at(10), 4);
                    state.undo(&Undo, window, cx);
                    assert!(
                        state.tokens().is_empty(),
                        "identity-only association is undoable"
                    );
                    assert_eq!(state.value().as_ref(), "问 @alice!");
                    state.redo(&Redo, window, cx);
                    assert_eq!(state.tokens()[0].token(), &token);
                    state.set_selected_range(6..7, cx);
                    assert_eq!(state.selected_range(), 4..10);
                    state.replace("", window, cx);
                    assert_eq!(state.value().as_ref(), "问 !");
                    assert!(state.tokens().is_empty());
                    state.undo(&Undo, window, cx);
                    assert_eq!(state.tokens()[0].token(), &token);
                    state.set_selected_range(0..0, cx);
                    state.replace("🙂", window, cx);
                    assert_eq!(state.tokens()[0].range(), 8..14);
                    state.undo(&Undo, window, cx);
                    assert_eq!(state.tokens()[0].range(), 4..10);
                    let before = state.content();
                    state
                        .replace_range_with_token(0..0, token.clone(), window, cx)
                        .expect("the same reference may occur twice");
                    assert_eq!(state.value().as_ref(), "@alice问 @alice!");
                    assert_eq!(state.tokens().len(), 2);
                    assert_eq!(state.tokens()[1].token(), &token);
                    state.undo(&Undo, window, cx);
                    assert_eq!(state.content(), before);
                    state.set_value(before.text().clone(), window, cx);
                    assert!(state.tokens().is_empty());
                    assert!(!state.undo_manager.has_undos());
                });
            })
            .unwrap();
    }

    #[gpui::test]
    fn test_inline_token_textarea_ime_and_modes(cx: &mut TestAppContext) {
        use crate::input::{InlineToken, InlineTokenError, InputContent};
        let view = InputView::build_textarea(cx, |state| state);
        view.window_handle
            .update(cx, |_, window, cx| {
                view.input.update(cx, |state, cx| {
                    let content = InputContent::new("@a@b\n后面")
                        .with_token(0..2, InlineToken::new("a", "@a"))
                        .unwrap()
                        .with_token(2..4, InlineToken::new("b", "@b"))
                        .unwrap();
                    state.set_value(content.clone(), window, cx);
                    state.set_selected_range(2..2, cx);
                    assert_eq!(state.previous_boundary(2), 0);
                    assert_eq!(state.next_boundary(2), 4);
                    state.replace_and_mark_text_in_range(Some(1..2), "中", Some(1..1), window, cx);
                    assert_eq!(state.value().as_ref(), "中@b\n后面");
                    assert_eq!(state.tokens().len(), 1);
                    assert_eq!(
                        state.replace_with_token(InlineToken::new("x", "x"), window, cx),
                        Err(InlineTokenError::CompositionActive)
                    );
                    state.replace_text_in_range(None, "中文", window, cx);
                    state.undo(&Undo, window, cx);
                    assert_eq!(state.content(), content);
                    state.redo(&Redo, window, cx);
                    assert_eq!(state.value().as_ref(), "中文@b\n后面");
                    state.undo(&Undo, window, cx);
                    state.replace_all("plain", window, cx);
                    assert!(state.tokens().is_empty());
                    state.undo(&Undo, window, cx);
                    assert_eq!(state.content(), content);
                });
            })
            .unwrap();
        let view = InputView::build(cx, |state| state);
        view.window_handle
            .update(cx, |_, window, cx| {
                view.input.update(cx, |state, cx| {
                    assert_eq!(
                        InputContent::new("a\u{301}")
                            .with_token(0..1, InlineToken::new("bad", "a"))
                            .err(),
                        Some(InlineTokenError::InvalidBoundary)
                    );
                    assert_eq!(
                        InputContent::new("@a@a")
                            .with_token(0..2, InlineToken::new("a", "@a"))
                            .unwrap()
                            .with_token(1..3, InlineToken::new("x", "a@"))
                            .err(),
                        Some(InlineTokenError::OverlappingTokens)
                    );
                    state
                        .replace_with_token(InlineToken::new("a", "@a"), window, cx)
                        .unwrap();
                    let before = state.content();
                    state.set_masked(true, window, cx);
                    assert!(!state.tokens_visible());
                    assert_eq!(
                        state.replace_with_token(InlineToken::new("b", "b"), window, cx),
                        Err(InlineTokenError::UnsupportedMode)
                    );
                    assert_eq!(state.content(), before);
                    state.undo(&Undo, window, cx);
                    assert!(state.tokens().is_empty());
                    state.redo(&Redo, window, cx);
                    assert_eq!(state.content(), before);
                    assert!(!state.tokens_visible());
                });
            })
            .unwrap();
    }

    use crate::theme::Theme;
    use gpui::{TestAppContext, VisualTestContext, size};

    use crate::input::{EditorMode, EditorState, InputMode, LanguageConfig, TextareaMode};

    fn set_test_syntax_provider(
        provider: Rc<dyn crate::input::SyntaxContextProvider>,
        cx: &mut App,
    ) {
        struct TestLanguages(Rc<dyn crate::input::SyntaxContextProvider>);
        impl crate::input::LanguageProvider for TestLanguages {
            fn language_name(&self, name: &str) -> SharedString {
                if matches!(name, "kt" | "kts") { "kotlin".into() } else { name.to_owned().into() }
            }

            fn syntax_context_provider(
                &self,
                _: &str,
            ) -> Option<Rc<dyn crate::input::SyntaxContextProvider>> {
                Some(self.0.clone())
            }
        }
        crate::input::set_language_provider(Rc::new(TestLanguages(provider)), cx);
    }

    struct TestRoot<M: InputModeKind>(Entity<InputBaseState<M>>);

    impl<M: InputModeKind> Render for TestRoot<M> {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().size_full().child(self.0.clone())
        }
    }

    struct InputView<M: InputModeKind> {
        input: Entity<InputBaseState<M>>,
        window_handle: gpui::WindowHandle<TestRoot<M>>,
    }

    /// Helper to open a state of one mode in a window for testing.
    impl<M: InputModeKind> InputView<M> {
        fn build_with(
            cx: &mut TestAppContext,
            make: impl FnOnce(&mut Window, &mut Context<InputBaseState<M>>) -> InputBaseState<M>
            + 'static,
        ) -> Self {
            let mut input: Option<Entity<InputBaseState<M>>> = None;

            let window = cx.update(|cx| {
                cx.open_window(Default::default(), |window, cx| {
                    // Set up the theme first
                    cx.set_global(Theme::default());
                    // Initialize input keybindings
                    super::super::init(cx);

                    input = Some(cx.new(|cx| make(window, cx)));

                    cx.new(|_| TestRoot(input.clone().unwrap()))
                })
                .unwrap()
            });

            Self {
                input: input.clone().unwrap(),
                window_handle: window,
            }
        }
    }

    impl InputView<EditorMode> {
        /// An editor state, for the tests that exercise code-editor behavior.
        fn new(cx: &mut TestAppContext) -> Self {
            Self::build_editor(cx, |state| state)
        }

        fn build_editor(
            cx: &mut TestAppContext,
            f: impl FnOnce(InputBaseState<EditorMode>) -> InputBaseState<EditorMode> + 'static,
        ) -> Self {
            Self::build_with(cx, move |window, cx| {
                f(crate::input::EditorState::new(window, cx).language("sql"))
            })
        }
    }

    impl InputView<TextareaMode> {
        fn build_textarea(
            cx: &mut TestAppContext,
            f: impl FnOnce(InputBaseState<TextareaMode>) -> InputBaseState<TextareaMode> + 'static,
        ) -> Self {
            Self::build_with(cx, move |window, cx| {
                f(crate::input::TextareaState::new(window, cx))
            })
        }
    }

    impl InputView<InputMode> {
        /// A single-line state, the default these tests were written against.
        fn build(
            cx: &mut TestAppContext,
            f: impl FnOnce(InputBaseState<InputMode>) -> InputBaseState<InputMode> + 'static,
        ) -> Self {
            Self::build_with(cx, move |window, cx| {
                f(crate::input::InputState::new(window, cx))
            })
        }
    }

    /// The frame is laid out by the application, which should not have to
    /// center a single line inside it.
    #[gpui::test]
    fn single_line_is_centered_in_a_taller_frame(cx: &mut TestAppContext) {
        struct Frame(Entity<InputBaseState<InputMode>>);
        impl Render for Frame {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                crate::input::InputBase::new("frame")
                    .h(px(60.))
                    .child(crate::input::Input::new(&self.0))
            }
        }

        cx.update(crate::init);
        let mut input = None;
        let window = cx.open_window(size(px(400.), px(100.)), |window, cx| {
            let state = cx.new(|cx| crate::input::InputState::new(window, cx).default_value("a"));
            input = Some(state.clone());
            Frame(state)
        });
        let input = input.unwrap();
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        cx.update(|window, cx| window.draw(cx).clear(cx));

        input.read_with(&cx, |state, _| {
            let line = state.input_bounds;
            assert_eq!(line.center().y, px(30.), "line {line:?}");
        });
    }

    /// Junction: the problem and the documentation come up together after
    /// the tooltip delay, and another symbol closes them.
    #[gpui::test]
    fn test_hover_popup(cx: &mut TestAppContext) {
        use crate::input::{Diagnostic, DiagnosticActions, DiagnosticEntry, HoverProvider};
        use std::{cell::Cell, rc::Rc, time::Duration};

        struct Provider(Rc<Cell<u64>>);
        impl HoverProvider for Provider {
            fn hover(
                &self,
                _: &Rope,
                offset: usize,
                _: &mut Window,
                _: &mut App,
            ) -> gpui::Task<anyhow::Result<Option<lsp_types::Hover>>> {
                gpui::Task::ready(Ok((offset < 4).then(|| lsp_types::Hover {
                    contents: lsp_types::HoverContents::Scalar(lsp_types::MarkedString::String(
                        "docs".into(),
                    )),
                    range: None,
                })))
            }

            fn diagnostic_actions(
                &self,
                _: &Rope,
                _: usize,
                _: &[DiagnosticEntry],
                _: &mut Window,
                cx: &mut App,
            ) -> gpui::Task<Option<DiagnosticActions>> {
                let timer = cx
                    .background_executor()
                    .timer(Duration::from_millis(self.0.get()));
                cx.spawn(async move |_| {
                    timer.await;
                    Some(DiagnosticActions {
                        fix: "Fix".into(),
                        fix_shortcut: "".into(),
                        more_shortcut: "".into(),
                        run_fix: Rc::new(|_, _| {}),
                        show_more: Rc::new(|_, _| {}),
                    })
                })
            }
        }

        cx.update(crate::init);
        let mut input = None;
        let window = cx.open_window(size(px(400.), px(100.)), |window, cx| {
            input = Some(cx.new(|cx| crate::input::EditorState::new(window, cx)));
            gpui::EmptyView
        });
        let input = input.unwrap();
        let wait = Rc::new(Cell::new(0));
        window
            .update(cx, |_, window, cx| {
                input.update(cx, |state, cx| {
                    state.set_value("name other bad", window, cx);
                    state.lsp_mut().hover_provider = Some(Rc::new(Provider(wait.clone())));
                    let text = state.text.clone();
                    let set = state.diagnostics_mut().unwrap();
                    set.reset(&text);
                    let at = |a, b| crate::input::Position::new(0, a)..crate::input::Position::new(0, b);
                    set.push(Diagnostic::new(at(0, 4), "Deprecated"));
                    set.push(Diagnostic::new(at(11, 14), "Bad"));
                });
            })
            .unwrap();
        let hover = |offset: usize, cx: &mut TestAppContext| {
            window
                .update(cx, |_, window, cx| {
                    input.update(cx, |state, cx| {
                        let event = gpui::MouseMoveEvent {
                            position: point(px(offset as f32), px(0.)),
                            ..Default::default()
                        };
                        state.handle_mouse_move(offset, 0, &event, window, cx);
                    })
                })
                .unwrap();
        };
        // Whether the documentation is there, and the problem with its fix.
        let shown = |cx: &mut TestAppContext| {
            input.read_with(cx, |state, _| {
                let problem = state
                    .diagnostic_popover()
                    .map(|p| (p.entries[0].message.to_string(), p.actions.is_some()));
                (state.hover_popover().is_some(), problem)
            })
        };
        let wait_for = |ms: u64, cx: &mut TestAppContext| {
            cx.executor().advance_clock(Duration::from_millis(ms));
            cx.run_until_parked();
        };

        hover(1, cx);
        wait_for(400, cx);
        assert_eq!(shown(cx), (false, None));
        wait_for(110, cx);
        assert_eq!(shown(cx), (true, Some(("Deprecated".into(), true))));
        hover(2, cx);
        assert!(shown(cx).0, "the same symbol keeps it");
        hover(7, cx);
        assert_eq!(shown(cx), (false, None), "another one closes it");
        wait_for(600, cx);
        assert_eq!(shown(cx), (false, None), "nothing to say there");

        // A slow quick fix comes after the problem.
        wait.set(1000);
        hover(12, cx);
        wait_for(510, cx);
        assert_eq!(shown(cx), (false, None));
        wait_for(310, cx);
        assert_eq!(shown(cx), (false, Some(("Bad".into(), false))));
        wait_for(800, cx);
        assert_eq!(shown(cx), (false, Some(("Bad".into(), true))));

        // Typing closes it.
        window
            .update(cx, |_, window, cx| {
                input.update(cx, |state, cx| state.replace_text_in_range(None, "x", window, cx))
            })
            .unwrap();
        assert_eq!(shown(cx), (false, None));
    }

    #[gpui::test]
    fn test_noop_scroll_notifies_diagnostic_dismissal(cx: &mut TestAppContext) {
        use std::{cell::Cell, rc::Rc};

        cx.update(crate::init);
        let mut input = None;
        let window = cx.open_window(size(px(400.), px(100.)), |window, cx| {
            input = Some(cx.new(|cx| crate::input::EditorState::new(window, cx)));
            gpui::EmptyView
        });
        let input = input.unwrap();
        input.update(cx, |state, cx| {
            state.input_bounds = Bounds::new(Point::default(), size(px(100.), px(20.)));
            state.scroll_size = size(px(100.), px(20.));
            state.present_diagnostic(vec![crate::input::DiagnosticEntry::default()], 0, None, cx);
        });
        let notifications = Rc::new(Cell::new(0));
        let count = notifications.clone();
        let _subscription =
            cx.update(|cx| cx.observe(&input, move |_, _| count.set(count.get() + 1)));

        window
            .update(cx, |_, window, cx| {
                input.update(cx, |state, cx| {
                    state.on_scroll_wheel(
                        &ScrollWheelEvent {
                            delta: gpui::ScrollDelta::Pixels(point(px(0.), px(-40.))),
                            ..Default::default()
                        },
                        window,
                        cx,
                    );
                    assert_eq!(state.scroll_handle.offset(), Point::default());
                    assert!(state.diagnostic_popover().is_none());
                });
            })
            .unwrap();
        assert_eq!(
            notifications.get(),
            1,
            "clearing a diagnostic must notify even when scrolling is clamped"
        );
        window
            .update(cx, |_, window, cx| {
                input.update(cx, |state, cx| {
                    state.on_scroll_wheel(
                        &ScrollWheelEvent {
                            delta: gpui::ScrollDelta::Pixels(point(px(0.), px(-40.))),
                            ..Default::default()
                        },
                        window,
                        cx,
                    );
                });
            })
            .unwrap();
        assert_eq!(notifications.get(), 1, "an unchanged input must stay quiet");
    }

    #[gpui::test]
    fn test_cursor_layout_consumer_updates_after_selection(cx: &mut TestAppContext) {
        use std::{cell::Cell, rc::Rc};
        struct Panel {
            input: Entity<crate::input::EditorState>,
            observed: Rc<Cell<Option<(Bounds<Pixels>, Pixels)>>>,
        }
        impl Render for Panel {
            fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
                self.observed.set(self.input.read(cx).cursor_layout());
                div().size_full().child(self.input.clone())
            }
        }
        struct Root(Entity<Panel>);
        impl Render for Root {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                div().size_full().child(
                    self.0
                        .clone()
                        .cached(gpui::StyleRefinement::default().size_full()),
                )
            }
        }
        cx.update(crate::init);
        let observed = Rc::new(Cell::new(None));
        let mut input = None;
        let window = cx.open_window(size(px(400.), px(100.)), |window, cx| {
            let state = cx.new(|cx| {
                let mut state = crate::input::EditorState::new(window, cx);
                state.set_value("abcdefgh", window, cx);
                state
            });
            input = Some(state.clone());
            Root(cx.new(|_| Panel {
                input: state,
                observed: observed.clone(),
            }))
        });
        cx.run_until_parked();
        let input = input.unwrap();
        let before = input.read_with(cx, |state, _| state.cursor_layout());
        // The caret geometry only exists once the input has painted, and a
        // notify sent from inside a draw marks the view dirty without asking
        // for another frame, so the consumer reads the geometry on the next
        // invalidation rather than during the paint that produced it.
        input.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();
        assert_eq!(observed.get(), before);
        window
            .update(cx, |_, _, cx| {
                input.update(cx, |state, cx| state.select_to_with_affinity(3, false, cx));
            })
            .unwrap();
        cx.run_until_parked();
        window.update(cx, |_, _, cx| cx.notify()).unwrap();
        let after = input.read_with(cx, |state, _| state.cursor_layout());
        assert_ne!(after, before, "the caret must actually move");
        assert_eq!(
            observed.get(),
            after,
            "render consumers must receive the newly painted caret geometry"
        );
    }

    #[gpui::test]
    fn test_input_scroll_offset_notifies_only_on_change(cx: &mut TestAppContext) {
        use std::{cell::Cell, rc::Rc};

        cx.update(crate::init);
        let mut input = None;
        let _window = cx.open_window(size(px(400.), px(100.)), |window, cx| {
            input = Some(cx.new(|cx| crate::input::InputState::new(window, cx)));
            gpui::EmptyView
        });
        let input = input.unwrap();
        let notifications = Rc::new(Cell::new(0));
        let count = notifications.clone();
        let _subscription =
            cx.update(|cx| cx.observe(&input, move |_, _| count.set(count.get() + 1)));

        input.update(cx, |state, _| {
            state.input_bounds = Bounds::new(Point::default(), size(px(100.), px(20.)));
            state.scroll_size = size(px(300.), px(20.));
        });
        for target in [
            None,
            Some(point(px(0.), px(0.))),
            Some(point(px(20.), px(50.))),
        ] {
            input.update(cx, |state, cx| state.update_scroll_offset(target, cx));
            assert_eq!(
                notifications.get(),
                0,
                "an unchanged clamped offset must stay quiet"
            );
        }
        input.update(cx, |state, cx| {
            state.update_scroll_offset(Some(point(px(-40.), px(0.))), cx);
            assert_eq!(state.scroll_handle.offset(), point(px(-40.), px(0.)));
        });
        assert_eq!(notifications.get(), 1, "a scroll must notify");
        input.update(cx, |state, cx| {
            state.update_scroll_offset(Some(point(px(-400.), px(50.))), cx);
            assert_eq!(state.scroll_handle.offset(), point(px(-200.), px(0.)));
        });
        assert_eq!(notifications.get(), 2);
        input.update(cx, |state, cx| {
            state.update_scroll_offset(Some(point(px(-500.), px(0.))), cx);
        });
        assert_eq!(
            notifications.get(),
            2,
            "clamping to the current offset must stay quiet"
        );
        input.update(cx, |state, cx| {
            state.scroll_size.width = px(110.);
            state.update_scroll_offset(None, cx);
            assert_eq!(state.scroll_handle.offset(), point(px(-10.), px(0.)));
        });
        assert_eq!(
            notifications.get(),
            3,
            "a smaller scroll range must clamp and notify"
        );
    }

    #[gpui::test]
    fn test_set_value_on_unfocused_input_stays_quiet(cx: &mut TestAppContext) {
        use std::{cell::Cell, rc::Rc};

        cx.update(crate::init);
        let mut input = None;
        let window = cx.open_window(size(px(400.), px(100.)), |window, cx| {
            input = Some(cx.new(|cx| crate::input::InputState::new(window, cx)));
            gpui::EmptyView
        });
        let input = input.unwrap();
        cx.run_until_parked();

        let notifications = Rc::new(Cell::new(0));
        let count = notifications.clone();
        let _subscription =
            cx.update(|cx| cx.observe(&input, move |_, _| count.set(count.get() + 1)));
        cx.run_until_parked();

        // Seeding a form is a write, so it notifies once. The input is not
        // focused and draws no caret, so nothing may notify after that.
        window
            .update(cx, |_, window, cx| {
                input.update(cx, |state, cx| state.set_value("seeded", window, cx));
            })
            .unwrap();
        cx.run_until_parked();
        let settled = notifications.get();

        cx.executor()
            .advance_clock(std::time::Duration::from_secs(3));
        cx.run_until_parked();

        assert_eq!(
            notifications.get(),
            settled,
            "an unfocused input is blinking, and every blink repaints the view it is in"
        );
    }

    #[gpui::test]
    fn test_input_does_not_invalidate_cached_parent_during_paint(cx: &mut TestAppContext) {
        use std::{cell::Cell, rc::Rc};

        struct Panel {
            input: Entity<crate::input::InputState>,
            renders: Rc<Cell<usize>>,
        }
        impl Render for Panel {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                self.renders.set(self.renders.get() + 1);
                div().size_full().child(self.input.clone())
            }
        }
        struct Root(Entity<Panel>);
        impl Render for Root {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                div().size_full().child(
                    self.0
                        .clone()
                        .cached(gpui::StyleRefinement::default().size_full()),
                )
            }
        }

        cx.update(crate::init);
        let renders = Rc::new(Cell::new(0));
        let mut input = None;
        let window = cx.open_window(size(px(400.), px(100.)), |window, cx| {
            let state = cx.new(|cx| crate::input::InputState::new(window, cx));
            input = Some(state.clone());
            Root(cx.new(|_| Panel {
                input: state,
                renders: renders.clone(),
            }))
        });
        cx.run_until_parked();
        let before = renders.get();
        assert!(before > 0);
        for _ in 0..60 {
            window.update(cx, |_, _, cx| cx.notify()).unwrap();
        }
        assert_eq!(
            renders.get(),
            before,
            "an idle input must not invalidate its cached parent"
        );

        let input = input.unwrap();
        window
            .update(cx, |_, window, cx| {
                input.update(cx, |state, cx| state.set_value("changed", window, cx));
            })
            .unwrap();
        assert!(
            renders.get() > before,
            "text changes must invalidate the parent"
        );
        // The first paint reports the changed text extent to layout consumers.
        window.update(cx, |_, _, cx| cx.notify()).unwrap();
        let before = renders.get();
        for _ in 0..60 {
            window.update(cx, |_, _, cx| cx.notify()).unwrap();
        }
        assert_eq!(renders.get(), before, "the edited input must settle again");

        cx.simulate_window_resize(window.into(), size(px(240.), px(100.)));
        cx.run_until_parked();
        assert!(renders.get() > before, "resizing must invalidate layout");
    }

    #[gpui::test]
    fn textarea_cursor_treats_crlf_as_one_newline(cx: &mut TestAppContext) {
        cx.update(crate::init);
        let view = InputView::build_textarea(cx, |state| state);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        cx.update(|window, cx| {
            view.input.update(cx, |state, cx| {
                for original in ["\r\nlast", "\u{feff}first\r\nlast\n", "first\nlast\r\n"] {
                    state.set_value(original, window, cx);
                    let newline = original.find('\n').unwrap();
                    let end = if original.as_bytes()[newline.saturating_sub(1)] == b'\r' {
                        newline - 1
                    } else {
                        newline
                    };
                    state.end(&MoveEnd, window, cx);
                    assert_eq!(state.cursor(), end);
                    state.right(&MoveRight, window, cx);
                    assert_eq!(state.cursor(), newline + 1);
                    state.left(&MoveLeft, window, cx);
                    assert_eq!(state.cursor(), end);
                    state.select_to_end_of_line(&SelectToEndOfLine, window, cx);
                    assert_eq!(state.selected_range(), end..end);
                    state.move_to_end(&MoveToEnd, window, cx);
                    assert_eq!(state.cursor(), original.len());
                    state.move_to_start(&MoveToStart, window, cx);
                    assert_eq!(state.cursor(), 0);
                    assert_eq!(state.value().as_bytes(), original.as_bytes());
                }
                // A lone CR is an ordinary character; it must not skip its neighbour.
                state.set_value("a\rb", window, cx);
                state.right(&MoveRight, window, cx);
                assert_eq!(state.cursor(), 1);
                state.right(&MoveRight, window, cx);
                assert_eq!(state.cursor(), 2);
            })
        });
    }

    #[gpui::test]
    fn only_a_multi_line_input_paints_scrollbars(cx: &mut TestAppContext) {
        cx.update(crate::init);

        // A single-line input keeps its caret in view by moving its own offset;
        // it has no viewport to drag, so a scrollbar in a text field is a
        // control that does not exist.
        let single = InputView::build(cx, |state| state);
        single
            .input
            .update(cx, |state, _| assert!(!state.shows_scrollbar()));

        let multi = InputView::build_textarea(cx, |state| state);
        multi
            .input
            .update(cx, |state, _| assert!(state.shows_scrollbar()));
    }

    #[gpui::test]
    fn context_menu_handler_is_deferred_and_respects_disabled(cx: &mut TestAppContext) {
        use std::{cell::Cell, rc::Rc};
        cx.update(crate::init);
        let input_view = InputView::new(cx);
        let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
        let input = input_view.input;
        let calls = Rc::new(Cell::new(0usize));
        let items = Rc::new(Cell::new(0usize));

        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                let calls2 = calls.clone();
                let items2 = items.clone();
                state.on_context_menu(Rc::new(move |menu, _, _, _, _| {
                    calls2.set(calls2.get() + 1);
                    items2.set(menu.items.len());
                }));
                state.handle_right_click_menu(point(px(0.), px(0.)), 0, window, cx);
            })
        });
        assert_eq!(calls.get(), 1);
        assert_eq!(items.get(), 0);

        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.disabled = true;
                state.handle_right_click_menu(point(px(0.), px(0.)), 0, window, cx);
            })
        });
        assert_eq!(calls.get(), 1);
    }

    #[gpui::test]
    fn test_readonly_rejects_user_edits_only(cx: &mut TestAppContext) {
        let input_view = InputView::new(cx);
        let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
        let input = input_view.input;

        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.set_value("hello", window, cx);
                state.set_readonly(true, cx);
            });
        });

        cx.update(|_, cx| {
            input.read_with(cx, |state, _| {
                assert!(!state.is_editable());
                assert!(!state.is_replaceable());
            });
        });

        // Junction: each rejected user edit tells the owner (IntelliJ's
        // "File is read-only" hint); programmatic edits don't.
        let rejected = std::rc::Rc::new(std::cell::Cell::new(0));
        cx.update(|_, cx| {
            let rejected = rejected.clone();
            cx.subscribe(&input, move |_, event: &InputEvent, _| {
                if matches!(event, InputEvent::ReadOnlyEdit) {
                    rejected.set(rejected.get() + 1);
                }
            })
            .detach();
        });

        // Typing (and IME) goes through the input handler, it must be rejected.
        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.replace_text_in_range(None, " world", window, cx);
                state.replace_and_mark_text_in_range(None, "あ", None, window, cx);
            });
        });
        cx.update(|_, cx| {
            input.read_with(cx, |state, _| assert_eq!(state.value(), "hello"));
        });
        assert_eq!(rejected.get(), 2);

        // The programmatic APIs are not limited by the readonly mode.
        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.insert(" world", window, cx);
                state.set_value("changed", window, cx);
            });
        });
        cx.update(|_, cx| {
            input.read_with(cx, |state, _| assert_eq!(state.value(), "changed"));
        });
        assert_eq!(rejected.get(), 2);

        // A disabled input rejects edits silently.
        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.set_disabled(true, cx);
                state.replace_text_in_range(None, "x", window, cx);
                state.set_disabled(false, cx);
            });
        });
        assert_eq!(rejected.get(), 2);

        // And the user can edit again after leaving the readonly mode.
        // The caret is at the start, because `set_value` has reset the selection.
        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.set_readonly(false, cx);
                state.replace_text_in_range(None, "!", window, cx);
            });
        });
        cx.update(|_, cx| {
            input.read_with(cx, |state, _| {
                assert!(state.is_editable());
                assert_eq!(state.value(), "!changed");
            });
        });
    }

    /// Regression test: editing at a caret that sits far outside the viewport
    /// must reveal it in one frame. The cursor-follow in `layout_cursors` runs
    /// only on the frame the selection changes, so its old one-line step left
    /// the caret offscreen after typing at the end of a long paste.
    #[gpui::test]
    fn test_edit_reveals_far_offscreen_caret(cx: &mut TestAppContext) {
        let mut input = None;
        let window = cx.open_window(size(px(720.), px(400.)), |window, cx| {
            cx.set_global(Theme::default());
            super::super::init(cx);
            let state = cx.new(|cx| crate::input::TextareaState::new(window, cx).auto_grow(1, 6));
            input = Some(state.clone());
            TestRoot(state)
        });
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        let input = input.unwrap();

        let text: String = (1..=100)
            .map(|i| format!("line {i}"))
            .collect::<Vec<_>>()
            .join("\n");
        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.set_value(text, window, cx);
                let end = state.text.len();
                state.set_selection(end, end);
            });
        });
        cx.run_until_parked();

        // The user scrolled back to the top to read the pasted text.
        cx.update(|_, cx| {
            input.update(cx, |state, cx| {
                state.scroll_handle.set_offset(point(px(0.), px(0.)));
                cx.notify();
            });
        });
        cx.run_until_parked();

        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.replace_text_in_range(None, "X", window, cx);
            });
        });
        cx.run_until_parked();

        cx.update(|_, cx| {
            input.read_with(cx, |state, _| {
                assert!(state.value().ends_with("line 100X"));
                let (caret, _) = state.cursor_layout().expect("caret painted");
                let viewport = state.input_bounds();
                let scroll_y = state.scroll_handle.offset().y;
                let top = caret.origin.y - viewport.origin.y + scroll_y;
                assert!(
                    top >= px(0.) && top + caret.size.height <= viewport.size.height,
                    "caret top {top:?} outside viewport height {:?} (scroll {scroll_y:?})",
                    viewport.size.height,
                );
            });
        });
    }

    /// Regression test: `scroll_to` at end-of-buffer must produce a deferred
    /// scroll target within the safe scroll range, so the painted frame
    /// matches what `update_scroll_offset` persists (no jitter). A small
    /// `cursor_surrounding_lines` override used to mismatch the hardcoded
    /// 3-line edge clearance in `scroll_to`, overshooting `safe_y_min`.
    #[gpui::test]
    fn test_scroll_to_eob_does_not_overshoot_safe_range(cx: &mut TestAppContext) {
        let input_view = InputView::new(cx);
        let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
        let input = input_view.input;

        // JetBrains-style: 1 trailing empty row + 1-line cursor surrounding.
        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.set_scroll_beyond_last_line(Some(1), window, cx);
                state.set_cursor_surrounding_lines(Some(1), window, cx);
                let text: String = (1..=50)
                    .map(|i| format!("line {i}"))
                    .collect::<Vec<_>>()
                    .join("\n");
                state.set_value(text, window, cx);
            });
        });
        cx.run_until_parked();

        // Sanity: paint populated `scroll_size` and `input_bounds` — without
        // these, `safe_y_min` below collapses to 0 and the assertion is vacuous.
        cx.update(|_, cx| {
            input.read_with(cx, |state, _| {
                assert!(
                    state.scroll_size.height > px(0.),
                    "scroll_size not populated by initial paint"
                );
                assert!(
                    state.input_bounds.size.height > px(0.),
                    "input_bounds not populated by initial paint"
                );
            });
        });

        // Move cursor to end with downward direction — same code path as a
        // `Down` keystroke at EOB. `scroll_to` runs synchronously inside
        // `move_to`; inspect `deferred_scroll_offset` in the same closure
        // before the next paint consumes and clears it.
        cx.update(|_, cx| {
            input.update(cx, |state, cx| {
                let end = state.text.len();
                state.move_to(end, Some(MoveDirection::Down), cx);

                let deferred = state
                    .deferred_scroll_offset
                    .expect("scroll_to should populate deferred_scroll_offset");
                let safe_y_min =
                    (-state.scroll_size.height + state.input_bounds.size.height).min(px(0.));

                assert!(
                    deferred.y >= safe_y_min,
                    "deferred_scroll_offset.y = {:?} below safe_y_min = {:?} \
                     — paint would jitter (Bug C regression)",
                    deferred.y,
                    safe_y_min,
                );
            });
        });
    }

    #[gpui::test]
    fn test_next_search_match_reveals_with_padding_after_manual_scroll(cx: &mut TestAppContext) {
        assert_search_reveals_with_padding_after_manual_scroll(false, cx);
    }

    #[gpui::test]
    fn test_previous_search_match_reveals_with_padding_after_manual_scroll(
        cx: &mut TestAppContext,
    ) {
        assert_search_reveals_with_padding_after_manual_scroll(true, cx);
    }

    #[gpui::test]
    fn test_page_up_and_down_scroll_a_page_and_keep_the_caret_on_screen(cx: &mut TestAppContext) {
        let input_view = InputView::new(cx);
        let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
        let input = input_view.input;
        let text = (0..300).map(|row| format!("line {row}")).collect::<Vec<_>>().join("\n");
        let caret = text.find("line 3").unwrap() + 2;
        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.set_value(text, window, cx);
                state.move_to(caret, None, cx);
            });
        });
        cx.run_until_parked();
        let row_col = |state: &InputBaseState<EditorMode>| {
            let p = state.text.offset_to_point(state.cursor());
            (p.row, p.column)
        };
        let rows = input.read_with(&cx, |state, _| {
            let line_height = state.last_layout.as_ref().unwrap().line_height;
            (state.input_bounds.size.height / line_height).floor() as usize
        });
        assert!(rows > 4);

        // Page Down: the view and the caret go down a page together.
        cx.update(|window, cx| input.update(cx, |state, cx| state.page(true, false, window, cx)));
        cx.run_until_parked();
        input.read_with(&cx, |state, _| {
            let line_height = state.last_layout.as_ref().unwrap().line_height;
            assert_eq!(state.scroll_handle.offset().y, -(line_height * rows as f32));
            assert_eq!(row_col(state), (3 + rows, 2));
            assert!(state.active_selection().is_empty());
        });

        // With Shift the selection grows by a page; Page Up takes it back.
        cx.update(|window, cx| input.update(cx, |state, cx| state.page(true, true, window, cx)));
        cx.run_until_parked();
        input.read_with(&cx, |state, _| {
            assert_eq!(row_col(state), (3 + 2 * rows, 2));
            let selected = state.active_selection();
            assert_eq!(state.text.offset_to_point(selected.start).row, 3 + rows);
        });
        cx.update(|window, cx| input.update(cx, |state, cx| state.page(false, true, window, cx)));
        cx.run_until_parked();
        input.read_with(&cx, |state, _| {
            let line_height = state.last_layout.as_ref().unwrap().line_height;
            assert_eq!(state.scroll_handle.offset().y, -(line_height * rows as f32));
            assert_eq!(row_col(state), (3 + rows, 2));
            assert!(state.active_selection().is_empty());
        });

        // At the top the view stays and the caret still moves up.
        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.page(false, false, window, cx);
                state.page(false, false, window, cx);
            })
        });
        cx.run_until_parked();
        input.read_with(&cx, |state, _| {
            assert_eq!(state.scroll_handle.offset().y, px(0.));
            assert_eq!(row_col(state).0, 0);
        });
    }

    #[gpui::test]
    fn test_scroll_caret_to_center_puts_its_row_a_third_down(cx: &mut TestAppContext) {
        let input_view = InputView::new(cx);
        let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
        let input = input_view.input;
        let text = (0..200).map(|row| format!("line {row}")).collect::<Vec<_>>().join("\n");
        let caret = text.find("line 100").unwrap();
        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.set_value(text, window, cx);
                state.move_to(caret, None, cx);
            });
        });
        cx.run_until_parked();
        cx.update(|_, cx| input.update(cx, |state, cx| state.scroll_caret_to_center(cx)));
        cx.run_until_parked();
        input.read_with(&cx, |state, _| {
            let line_height = state.last_layout.as_ref().unwrap().line_height;
            let height = state.input_bounds.size.height;
            assert!(height > line_height * 6.);
            assert_eq!(state.scroll_handle.offset().y, -(line_height * 100. - height / 3.));
            assert_eq!(state.cursor(), caret);
        });
        // Near the top it can't go above the text.
        cx.update(|_, cx| {
            input.update(cx, |state, cx| {
                state.move_to(0, None, cx);
                state.scroll_caret_to_center(cx);
            })
        });
        cx.run_until_parked();
        input.read_with(&cx, |state, _| assert_eq!(state.scroll_handle.offset().y, px(0.)));
    }

    #[gpui::test]
    fn test_navigation_scroll_waits_for_the_layout(cx: &mut TestAppContext) {
        let input_view = InputView::new(cx);
        let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
        let input = input_view.input;
        let text = (0..200).map(|row| format!("line {row}")).collect::<Vec<_>>().join("\n");
        let at = |row: usize| text.find(&format!("line {row}\n")).unwrap();
        let (caret, near, top) = (at(100), at(102), at(2));
        // Before the first layout (a file just opened): scrolled by the
        // size it is laid out at.
        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.set_value(text.clone(), window, cx);
                state.move_to(caret, None, cx);
                state.scroll_caret_to_center_on_layout(false, cx);
            });
        });
        cx.run_until_parked();
        let third = |state: &InputBaseState<EditorMode>, row: f32| {
            let line_height = state.last_layout.as_ref().unwrap().line_height;
            -(line_height * row - state.input_bounds.size.height / 3.)
        };
        input.read_with(&cx, |state, _| {
            assert_eq!(state.scroll_handle.offset().y, third(state, 100.));
            assert!(state.pending_center.is_none());
        });
        // A row in view stays put, unless the scroll is IntelliJ's `CENTER`.
        cx.update(|_, cx| {
            input.update(cx, |state, cx| {
                state.move_to(near, None, cx);
                state.scroll_caret_to_center_on_layout(false, cx);
            })
        });
        cx.run_until_parked();
        input.read_with(&cx, |state, _| assert_eq!(state.scroll_handle.offset().y, third(state, 100.)));
        cx.update(|_, cx| input.update(cx, |state, cx| state.scroll_caret_to_center_on_layout(true, cx)));
        cx.run_until_parked();
        input.read_with(&cx, |state, _| assert_eq!(state.scroll_handle.offset().y, third(state, 102.)));
        // Out of view, near the top: as far up as the text goes.
        cx.update(|_, cx| {
            input.update(cx, |state, cx| {
                state.move_to(top, None, cx);
                state.scroll_caret_to_center_on_layout(false, cx);
            })
        });
        cx.run_until_parked();
        input.read_with(&cx, |state, _| assert_eq!(state.scroll_handle.offset().y, px(0.)));
    }

    #[gpui::test]
    fn test_center_up_and_down_scroll_past_the_third(cx: &mut TestAppContext) {
        let input_view = InputView::new(cx);
        let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
        let input = input_view.input;
        let text = (0..200).map(|row| format!("line {row}")).collect::<Vec<_>>().join("\n");
        let at = |row: usize| text.find(&format!("line {row}\n")).unwrap();
        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.set_value(text.clone(), window, cx);
                state.move_to(at(100), None, cx);
                state.scroll_caret_to_center_on_layout(true, cx);
            });
        });
        cx.run_until_parked();
        let (third, rows) = input.read_with(&cx, |state, _| {
            let line_height = state.last_layout.as_ref().unwrap().line_height;
            let height = state.input_bounds.size.height;
            (move |row: f32| -(line_height * row - height / 3.), (height / line_height) as usize)
        });
        assert!(rows >= 8, "{rows} rows");
        let scroll = |cx: &mut VisualTestContext, row: usize, kind: CaretScroll| {
            cx.update(|_, cx| {
                input.update(cx, |state, cx| {
                    state.move_to(at(row), None, cx);
                    state.scroll_caret_on_layout(kind, cx);
                })
            });
            cx.run_until_parked();
            input.read_with(cx, |state, _| state.scroll_handle.offset().y)
        };
        // Row 100 is at the third: a row above it in view stays put going
        // down, and a row below it is brought up to the third.
        assert_eq!(scroll(&mut cx, 99, CaretScroll::CenterDown), third(100.));
        assert_eq!(scroll(&mut cx, 101, CaretScroll::CenterDown), third(101.));
        // Going up, the mirror image.
        assert_eq!(scroll(&mut cx, 103, CaretScroll::CenterUp), third(101.));
        assert_eq!(scroll(&mut cx, 100, CaretScroll::CenterUp), third(100.));
        // `MakeVisible` leaves either in view.
        assert_eq!(scroll(&mut cx, 102, CaretScroll::MakeVisible), third(100.));
    }

    #[gpui::test]
    fn test_top_inset_keeps_the_caret_out_from_under_it(cx: &mut TestAppContext) {
        let input_view = InputView::new(cx);
        let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
        let input = input_view.input;
        let text = (0..200).map(|row| format!("line {row}")).collect::<Vec<_>>().join("\n");
        let at = |row: usize| text.find(&format!("line {row}\n")).unwrap();
        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.set_value(text.clone(), window, cx);
                state.move_to(at(100), None, cx);
                state.scroll_caret_to_center_on_layout(true, cx);
            });
        });
        cx.run_until_parked();
        let (line_height, height) = input.read_with(&cx, |state, _| {
            (state.last_layout.as_ref().unwrap().line_height, state.input_bounds.size.height)
        });
        let inset = line_height * 3.;
        // Navigation centers in what the inset leaves of the view.
        cx.update(|_, cx| {
            input.update(cx, |state, cx| {
                state.set_top_inset(inset);
                state.scroll_caret_to_center_on_layout(true, cx);
            })
        });
        cx.run_until_parked();
        let top = line_height * 100. - (height - inset) / 3. - inset;
        input.read_with(&cx, |state, _| assert_eq!(state.scroll_handle.offset().y, -top));
        // A caret moved up under the inset scrolls back out.
        let first = (top / line_height).ceil() as usize;
        cx.update(|_, cx| input.update(cx, |state, cx| state.move_to(at(first + 1), None, cx)));
        cx.run_until_parked();
        input.read_with(&cx, |state, _| {
            let caret_top = line_height * (first + 1) as f32 + state.scroll_handle.offset().y;
            assert!(caret_top >= inset, "caret at {caret_top:?}, inset {inset:?}");
        });
    }

    #[gpui::test]
    fn test_scroll_lines_and_move_caret_to_page_edges(cx: &mut TestAppContext) {
        let input_view = InputView::new(cx);
        let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
        let input = input_view.input;
        let text = (0..200).map(|row| format!("line {row}")).collect::<Vec<_>>().join("\n");
        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.set_value(text, window, cx);
                state.move_to(3, None, cx);
            });
        });
        cx.run_until_parked();
        // Half of row 50 is scrolled off the top.
        cx.update(|_, cx| {
            input.update(cx, |state, cx| {
                let line_height = state.last_layout.as_ref().unwrap().line_height;
                state.set_scroll_offset(point(px(0.), -line_height * 50.5), cx);
            });
        });
        cx.run_until_parked();
        let row_col = |state: &InputBaseState<EditorMode>, offset: usize| {
            let p = state.text.offset_to_point(offset);
            (p.row, p.column)
        };

        // Scroll Down moves the view one line and leaves the caret.
        cx.update(|_, cx| {
            input.update(cx, |state, cx| {
                let before = state.scroll_handle.offset().y;
                let line_height = state.last_layout.as_ref().unwrap().line_height;
                state.scroll_by_lines(1, cx);
                assert_eq!(state.scroll_handle.offset().y, before - line_height);
                state.scroll_by_lines(-1, cx);
                assert_eq!(state.scroll_handle.offset().y, before);
                assert_eq!(state.cursor(), 3);
            });
        });
        cx.run_until_parked();

        // Page Top: the first row wholly in view, same column.
        cx.update(|window, cx| {
            input.update(cx, |state, cx| state.move_caret_to_page_edge(false, false, window, cx));
        });
        cx.run_until_parked();
        input.read_with(&cx, |state, _| {
            assert_eq!(row_col(state, state.cursor()), (51, 3));
            assert!(state.active_selection().is_empty());
        });

        // Page Bottom with Selection: the last row wholly in view.
        cx.update(|window, cx| {
            input.update(cx, |state, cx| state.move_caret_to_page_edge(true, true, window, cx));
        });
        cx.run_until_parked();
        input.read_with(&cx, |state, _| {
            let line_height = f32::from(state.last_layout.as_ref().unwrap().line_height);
            let height = f32::from(state.input_bounds.size.height);
            let last = ((50.5 * line_height + height) / line_height).floor() as usize - 1;
            let sel = state.active_selection();
            assert_eq!(row_col(state, sel.start), (51, 3));
            assert_eq!(row_col(state, sel.end), (last, 3));
            assert!(state.visible_row_range().unwrap().contains(&last));
        });
    }

    fn assert_search_reveals_with_padding_after_manual_scroll(
        previous: bool,
        cx: &mut TestAppContext,
    ) {
        let input_view = InputView::new(cx);
        let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
        let input = input_view.input;
        let text = (0..160)
            .map(|row| {
                if matches!(row, 20 | 60 | 100) {
                    format!("match on row {row}")
                } else {
                    format!("line {row}")
                }
            })
            .collect::<Vec<_>>()
            .join("\n");
        let start = text.match_indices("match").nth(1).unwrap().0;
        let expected_match = start..start + "match".len();
        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.set_cursor_surrounding_lines(Some(3), window, cx);
                state.set_value(text, window, cx);
                state.set_search_query("match", true, cx);
                if previous {
                    state.search_session.matcher.next();
                    state.search_session.matcher.next();
                }
            });
        });
        cx.run_until_parked();
        cx.update(|_, cx| {
            input.update(cx, |state, cx| {
                let line_height = state.last_layout.as_ref().unwrap().line_height;
                let y = if previous { px(0.) } else { -line_height * 80. };
                state.set_scroll_offset(point(px(0.), y), cx);
            });
        });
        cx.run_until_parked();
        input.read_with(&cx, |state, _| {
            let visible = state.visible_row_range().unwrap();
            if previous {
                assert!(visible.end <= 60, "target must be below the viewport");
            } else {
                assert!(visible.start > 60, "target must be above the viewport");
            }
        });
        cx.update(|_, cx| {
            input.update(cx, |state, cx| {
                let range = if previous {
                    state.previous_search_match(cx)
                } else {
                    state.next_search_match(cx)
                };
                assert_eq!(range, Some(expected_match));
                assert_eq!(state.search_session.matcher.label(), "2/3");
            });
        });
        cx.run_until_parked();
        input.read_with(&cx, |state, _| {
            assert!(state.visible_row_range().unwrap().contains(&60));
            let line_height = state.last_layout.as_ref().unwrap().line_height;
            let target_y = line_height * 60. + state.scroll_handle.offset().y;
            // Three lines of edge clearance include the matched line itself.
            assert!(target_y >= line_height * 2. - px(0.1));
            assert!(
                target_y + line_height * 3.
                    <= state.last_bounds.as_ref().unwrap().size.height + px(0.1),
                "search must preserve the configured surrounding-line padding"
            );
        });
    }

    /// A host that wants the search shortcut for its own search UI.
    struct SearchHost {
        editor: Entity<InputBaseState<EditorMode>>,
        search_requests: Rc<Cell<usize>>,
    }

    impl Render for SearchHost {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let search_requests = self.search_requests.clone();
            div()
                .size_full()
                .on_action(cx.listener(move |_, _: &Search, _, _| {
                    search_requests.set(search_requests.get() + 1);
                }))
                .child(self.editor.clone())
        }
    }

    /// Opens an editor inside [`SearchHost`], focused, and presses the search
    /// shortcut once. Returns the editor and the host's request count.
    fn press_search_shortcut(
        cx: &mut TestAppContext,
        searchable: bool,
    ) -> (Entity<InputBaseState<EditorMode>>, Rc<Cell<usize>>) {
        let search_requests = Rc::new(Cell::new(0));
        let mut editor = None;
        let window = cx.update(|cx| {
            cx.open_window(Default::default(), |window, cx| {
                cx.set_global(Theme::default());
                super::super::init(cx);
                let state =
                    cx.new(|cx| crate::input::EditorState::new(window, cx).searchable(searchable));
                editor = Some(state.clone());
                cx.new(|_| SearchHost {
                    editor: state,
                    search_requests: search_requests.clone(),
                })
            })
            .unwrap()
        });
        let editor = editor.unwrap();
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        cx.update(|window, cx| {
            editor.update(cx, |state, cx| state.focus(window, cx));
        });
        cx.run_until_parked();
        #[cfg(target_os = "macos")]
        cx.simulate_keystrokes("cmd-f");
        #[cfg(not(target_os = "macos"))]
        cx.simulate_keystrokes("ctrl-f");
        cx.run_until_parked();
        (editor, search_requests)
    }

    #[gpui::test]
    fn test_search_shortcut_reaches_the_host_when_not_searchable(cx: &mut TestAppContext) {
        let (editor, search_requests) = press_search_shortcut(cx, false);
        assert_eq!(search_requests.get(), 1);
        editor.read_with(cx, |state, _| {
            assert!(!state.search_session().open);
            assert!(!state.search_session().is_active());
        });
    }

    #[gpui::test]
    fn test_search_shortcut_opens_the_panel_when_searchable(cx: &mut TestAppContext) {
        let (editor, search_requests) = press_search_shortcut(cx, true);
        assert_eq!(search_requests.get(), 0);
        editor.read_with(cx, |state, _| {
            assert!(state.search_session().open);
            assert!(state.search_session().is_active());
        });
    }

    #[gpui::test]
    fn test_set_search_query_highlights_without_the_panel(cx: &mut TestAppContext) {
        let input_view = InputView::build_editor(cx, |state| state.searchable(false));
        let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
        let input = input_view.input;
        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.set_value("foo bar foo", window, cx);
                state.set_search_query("foo", true, cx);
            });
        });
        cx.run_until_parked();
        input.read_with(&cx, |state, _| {
            let session = state.search_session();
            assert!(session.is_active());
            assert!(!session.open);
            assert_eq!(session.matcher.len(), 2);
        });
        cx.update(|_, cx| {
            input.update(cx, |state, cx| state.close_search(cx));
        });
        input.read_with(&cx, |state, _| {
            assert!(!state.search_session().is_active());
        });
    }

    /// A closed search skips rescanning on edits, so every path that reads
    /// the matches again must see the edited text, not the text at close.
    #[gpui::test]
    fn test_closed_search_resyncs_matches_after_edits(cx: &mut TestAppContext) {
        let input_view = InputView::build_editor(cx, |state| state.searchable(false));
        let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
        let input = input_view.input;
        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.set_value("foo bar foo", window, cx);
                state.set_search_query("foo", true, cx);
                state.close_search(cx);

                state.set_value("bar foo", window, cx);
                assert_eq!(state.next_search_match(cx), Some(4..7));

                state.set_value("foo foo foo", window, cx);
                state.set_search_query("foo", true, cx);
                assert_eq!(state.search_session().matcher.len(), 3);
            });
        });
    }

    #[gpui::test]
    fn test_search_reveals_offscreen_wrapped_match(cx: &mut TestAppContext) {
        let input_view = InputView::new(cx);
        let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
        let input = input_view.input;
        let text = format!(
            "match\n{}\n{}match\n{}",
            "line\n".repeat(80),
            "wrapped text ".repeat(500),
            "line\n".repeat(80)
        );
        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.set_cursor_surrounding_lines(Some(3), window, cx);
                state.set_value(text, window, cx);
                state.set_search_query("match", true, cx);
            });
        });
        cx.run_until_parked();
        cx.update(|_, cx| {
            input.update(cx, |state, cx| {
                state.next_search_match(cx).unwrap();
            });
        });
        cx.run_until_parked();
        input.read_with(&cx, |state, _| {
            let range = state.search_session.matcher.matched_ranges()[1].clone();
            let layout = state.last_layout.as_ref().unwrap();
            let (_, _, position) = state.line_and_position_for_offset(range.end);
            let y = position.expect("wrapped match must be laid out").y
                + state.scroll_handle.offset().y;
            assert!(y >= layout.line_height * 2. - px(0.1));
            assert!(
                y + layout.line_height * 3. <= state.last_bounds.unwrap().size.height + px(0.1),
                "wrapped match must retain surrounding display rows"
            );
        });
    }

    #[gpui::test]
    fn test_number_step(cx: &mut TestAppContext) {
        let input = InputView::build(cx, |state| state).input;

        cx.update(|cx| {
            input.update(cx, |_state, cx| {
                assert_eq!(
                    NumberStep::from(5.).value(123., StepAction::Increment, cx),
                    5.
                );

                // The step can differ by direction at a boundary: at 1.0 it
                // is 0.1 going down and 0.5 going up.
                let step = NumberStep::by_value(|value, action, _cx| {
                    let below = match action {
                        StepAction::Increment => value < 1.0,
                        StepAction::Decrement => value <= 1.0,
                    };
                    if below { 0.1 } else { 0.5 }
                });
                assert_eq!(step.value(0.5, StepAction::Increment, cx), 0.1);
                assert_eq!(step.value(1.0, StepAction::Increment, cx), 0.5);
                assert_eq!(step.value(1.0, StepAction::Decrement, cx), 0.1);
                assert_eq!(step.value(2.0, StepAction::Decrement, cx), 0.5);
            });
        });
    }

    #[gpui::test]
    fn test_number_input_normalization(cx: &mut TestAppContext) {
        let input_view = InputView::build(cx, |state| {
            state.mask_pattern(MaskPattern::Number {
                separator: None,
                fraction: None,
            })
        });
        let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
        let input = input_view.input;

        // Full-width digits and the ideographic full stop are normalized,
        // and the cursor is at the end (in normalized bytes, not the
        // original 12 bytes).
        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.replace_text_in_range(None, "12。5", window, cx);
            });
        });
        cx.run_until_parked();
        cx.update(|_, cx| {
            input.read_with(cx, |state, _| {
                assert_eq!(state.value(), "12.5");
                let cursor: Range<usize> = state.selected_range();
                assert_eq!(cursor, 4..4);
            });
        });

        // Non-numeric input is rejected.
        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.replace_text_in_range(None, "abc", window, cx);
            });
        });
        cx.run_until_parked();
        cx.update(|_, cx| {
            input.read_with(cx, |state, _| {
                assert_eq!(state.value(), "12.5");
            });
        });

        // A bare leading dot is kept as-is (normalized from the ideographic
        // full stop), not completed to "0.", so it stays editable.
        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                let range = state.range_to_utf16(&(0..state.text.len()));
                state.replace_text_in_range(Some(range), "。", window, cx);
            });
        });
        cx.run_until_parked();
        cx.update(|_, cx| {
            input.read_with(cx, |state, _| {
                assert_eq!(state.value(), ".");
                let cursor: Range<usize> = state.selected_range();
                assert_eq!(cursor, 1..1);
            });
        });
    }

    #[gpui::test]
    fn test_mask_pattern_accepts_non_ascii_text(cx: &mut TestAppContext) {
        let input_view = InputView::build(cx, |state| state.mask_pattern("9999年99月"));
        let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
        let input = input_view.input;

        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.replace_text_in_range(None, "2024年12月", window, cx);
            });
        });
        cx.run_until_parked();
        cx.update(|_, cx| {
            input.read_with(cx, |state, _| {
                assert_eq!(state.value(), "2024年12月");
            });
        });
    }

    #[gpui::test]
    fn test_number_input_normalization_with_separator(cx: &mut TestAppContext) {
        let input_view = InputView::build(cx, |state| {
            state.mask_pattern(MaskPattern::Number {
                separator: Some(','),
                fraction: Some(2),
            })
        });
        let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
        let input = input_view.input;

        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.replace_text_in_range(None, "1234", window, cx);
            });
        });
        cx.run_until_parked();
        cx.update(|_, cx| {
            input.read_with(cx, |state, _| {
                assert_eq!(state.value(), "1,234");
                assert_eq!(state.unmask_value(), "1234");
            });
        });
    }

    #[gpui::test]
    fn test_number_input_clamp_on_blur(cx: &mut TestAppContext) {
        let input_view = InputView::build(cx, |state| {
            state
                .mask_pattern(MaskPattern::Number {
                    separator: None,
                    fraction: None,
                })
                .min(10.)
                .max(100.)
        });
        let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
        let input = input_view.input;

        // Out-of-range values are allowed while typing, and clamped on blur.
        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.replace_text_in_range(None, "1000", window, cx);
                assert_eq!(state.value(), "1000");
                state.clamp_number_value(window, cx);
                assert_eq!(state.value(), "100");

                let range = state.range_to_utf16(&(0..state.text.len()));
                state.replace_text_in_range(Some(range), "1", window, cx);
                assert_eq!(state.value(), "1");
                state.clamp_number_value(window, cx);
                assert_eq!(state.value(), "10");
            });
        });
    }

    #[gpui::test]
    fn test_number_input_undo_with_mask(cx: &mut TestAppContext) {
        let input_view = InputView::build(cx, |state| {
            state.mask_pattern(MaskPattern::Number {
                separator: Some(','),
                fraction: None,
            })
        });
        let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
        let input = input_view.input;

        // When the mask changes the text (regrouping separators), a
        // whole-document change is recorded, so undo/redo can restore it.
        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.replace_text_in_range(None, "1234", window, cx);
                assert_eq!(state.value(), "1,234");
                state.replace_text_in_range(None, "5", window, cx);
                assert_eq!(state.value(), "12,345");

                // Each whole-document mask rewrite is an atomic undo step.
                // Before the whole-document history fix, undo produced a
                // corrupted value like "1,2344".
                state.undo(&Undo, window, cx);
                assert_eq!(state.value(), "1,234");
                state.undo(&Undo, window, cx);
                assert_eq!(state.value(), "");
                state.redo(&Redo, window, cx);
                assert_eq!(state.value(), "1,234");
                state.redo(&Redo, window, cx);
                assert_eq!(state.value(), "12,345");
            });
        });
    }

    #[gpui::test]
    fn test_undo_manager_coalesces_adjacent_typing_transactions(cx: &mut TestAppContext) {
        let input_view = InputView::build(cx, |state| state);
        let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
        let input = input_view.input;

        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.replace_text_in_range(None, "a", window, cx);
                state.replace_text_in_range(None, "b", window, cx);
                assert_eq!(state.value(), "ab");

                state.undo(&Undo, window, cx);
                assert_eq!(state.value(), "");
            });
        });
    }

    /// Junction: a name typed over the selected one is one undo step, and
    /// steps joined undo together.
    #[gpui::test]
    fn test_undo_of_typing_over_a_selection(cx: &mut TestAppContext) {
        let input_view = InputView::build(cx, |state| state.default_value("one two one"));
        let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
        let input = input_view.input;

        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.set_selected_range(0..3, cx);
                for typed in ["n", "e", "w"] {
                    state.replace_text_in_range(None, typed, window, cx);
                }
                assert_eq!(state.value().as_ref(), "new two one");
                state.undo(&Undo, window, cx);
                assert_eq!((state.value().as_ref(), state.selected_range()), ("one two one", 0..3));
                state.redo(&Redo, window, cx);
                assert_eq!(state.value().as_ref(), "new two one");

                let depth = state.undo_depth();
                state.edit_range(8..11, "new", window, cx);
                state.edit_range(3..4, "", window, cx);
                state.join_undo_since(depth, 5);
                state.replace_text_in_range(None, "!", window, cx);
                assert_eq!(state.value().as_ref(), "new!two new");
                state.undo(&Undo, window, cx);
                assert_eq!(state.value().as_ref(), "newtwo new");
                state.undo(&Undo, window, cx);
                assert_eq!((state.value().as_ref(), state.selected_range()), ("new two one", 5..5));
                state.redo(&Redo, window, cx);
                assert_eq!(state.value().as_ref(), "newtwo new");
            });
        });
    }

    /// Junction: `edit_range` undone puts the caret back, selecting nothing.
    #[gpui::test]
    fn test_undo_of_edit_range_restores_the_caret(cx: &mut TestAppContext) {
        let input_view = InputView::build(cx, |state| state.default_value("one two three"));
        let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
        let input = input_view.input;

        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.set_selected_range(10..10, cx);
                state.edit_range(4..7, "2", window, cx);
                assert_eq!((state.value().as_ref(), state.selected_range()), ("one 2 three", 5..5));
                state.undo(&Undo, window, cx);
                assert_eq!((state.value().as_ref(), state.selected_range()), ("one two three", 10..10));
            });
        });
    }

    #[gpui::test]
    fn test_undo_manager_cursor_movement_splits_typing(cx: &mut TestAppContext) {
        let input_view = InputView::build(cx, |state| state);
        let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
        let input = input_view.input;

        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.replace_text_in_range(None, "a", window, cx);
                state.replace_text_in_range(None, "b", window, cx);
                state.left(&MoveLeft, window, cx);
                state.replace_text_in_range(None, "x", window, cx);
                assert_eq!(state.value(), "axb");

                state.undo(&Undo, window, cx);
                assert_eq!(state.value(), "ab");
                state.undo(&Undo, window, cx);
                assert_eq!(state.value(), "");
            });
        });
    }

    #[gpui::test]
    fn test_undo_manager_splits_backward_and_forward_delete(cx: &mut TestAppContext) {
        let input_view = InputView::build(cx, |state| state);
        let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
        let input = input_view.input;

        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.set_value("abcd", window, cx);
                state.set_selected_range(2..2, cx);
                state.backspace(&Backspace, window, cx);
                state.delete(&Delete, window, cx);
                assert_eq!(state.value(), "ad");

                state.undo(&Undo, window, cx);
                assert_eq!(state.value(), "acd");
                state.undo(&Undo, window, cx);
                assert_eq!(state.value(), "abcd");
            });
        });
    }

    #[gpui::test]
    fn test_undo_manager_coalesces_directional_character_deletes(cx: &mut TestAppContext) {
        let input_view = InputView::build(cx, |state| state);
        let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
        let input = input_view.input;

        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.set_value("abcd", window, cx);
                state.backspace(&Backspace, window, cx);
                state.backspace(&Backspace, window, cx);
                assert_eq!(state.value(), "ab");
                state.undo(&Undo, window, cx);
                assert_eq!(state.value(), "abcd");
                assert_eq!(state.selected_range(), 4..4);

                state.set_value("abcd", window, cx);
                state.set_selected_range(1..1, cx);
                state.delete(&Delete, window, cx);
                state.delete(&Delete, window, cx);
                assert_eq!(state.value(), "ad");
                state.undo(&Undo, window, cx);
                assert_eq!(state.value(), "abcd");
                assert_eq!(state.selected_range(), 1..1);
            });
        });
    }

    #[gpui::test]
    fn test_undo_manager_atomic_paste_isolated_from_typing(cx: &mut TestAppContext) {
        let input_view = InputView::build(cx, |state| state);
        let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
        let input = input_view.input;

        cx.update(|window, cx| {
            cx.write_to_clipboard(ClipboardItem::new_string("P".to_string()));
            input.update(cx, |state, cx| {
                state.replace_text_in_range(None, "a", window, cx);
                state.paste(&Paste, window, cx);
                state.replace_text_in_range(None, "b", window, cx);
                assert_eq!(state.value(), "aPb");

                state.undo(&Undo, window, cx);
                assert_eq!(state.value(), "aP");
                state.undo(&Undo, window, cx);
                assert_eq!(state.value(), "a");
                state.undo(&Undo, window, cx);
                assert_eq!(state.value(), "");
            });
        });
    }

    #[gpui::test]
    fn test_undo_manager_programmatic_insert_is_atomic(cx: &mut TestAppContext) {
        let input_view = InputView::build(cx, |state| state);
        let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
        let input = input_view.input;

        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.replace_text_in_range(None, "a", window, cx);
                state.insert("P", window, cx);
                state.replace_text_in_range(None, "b", window, cx);
                assert_eq!(state.value(), "aPb");

                state.undo(&Undo, window, cx);
                assert_eq!(state.value(), "aP");
                state.undo(&Undo, window, cx);
                assert_eq!(state.value(), "a");
            });
        });
    }

    #[gpui::test]
    fn test_undo_manager_selection_round_trip_splits_typing(cx: &mut TestAppContext) {
        let input_view = InputView::build(cx, |state| state);
        let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
        let input = input_view.input;

        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.replace_text_in_range(None, "a", window, cx);
                state.replace_text_in_range(None, "b", window, cx);
                state.select_all(window, cx);
                state.unselect(window, cx);
                state.replace_text_in_range(None, "c", window, cx);

                state.undo(&Undo, window, cx);
                assert_eq!(state.value(), "ab");
                state.undo(&Undo, window, cx);
                assert_eq!(state.value(), "");
            });
        });
    }

    #[gpui::test]
    fn test_undo_manager_enter_is_atomic(cx: &mut TestAppContext) {
        let input_view = InputView::build_textarea(cx, |state| state);
        let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
        let input = input_view.input;

        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.replace_text_in_range(None, "a", window, cx);
                state.enter(
                    &Enter {
                        secondary: false,
                        shift: false,
                    },
                    window,
                    cx,
                );
                state.replace_text_in_range(None, "b", window, cx);

                state.undo(&Undo, window, cx);
                assert_eq!(state.value(), "a\n");
                state.undo(&Undo, window, cx);
                assert_eq!(state.value(), "a");
                state.undo(&Undo, window, cx);
                assert_eq!(state.value(), "");
            });
        });
    }

    #[gpui::test]
    fn test_undo_manager_single_line_return_commits_the_typing_session(cx: &mut TestAppContext) {
        let input_view = InputView::build(cx, |state| state);
        let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
        let input = input_view.input;

        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                for part in ["a", "b", "c"] {
                    state.replace_text_in_range(None, part, window, cx);
                }
                state.enter(
                    &Enter {
                        secondary: false,
                        shift: false,
                    },
                    window,
                    cx,
                );
                for part in ["d", "e", "f"] {
                    state.replace_text_in_range(None, part, window, cx);
                }
                assert_eq!(state.value(), "abcdef");

                state.undo(&Undo, window, cx);
                assert_eq!(state.value(), "abc");
                state.undo(&Undo, window, cx);
                assert_eq!(state.value(), "");
            });
        });
    }

    #[gpui::test]
    fn test_undo_manager_submit_on_enter_commits_the_textarea_session(cx: &mut TestAppContext) {
        let input_view = InputView::build_textarea(cx, |state| state.submit_on_enter(true));
        let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
        let input = input_view.input;

        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.replace_text_in_range(None, "before submit", window, cx);
                state.enter(
                    &Enter {
                        secondary: false,
                        shift: false,
                    },
                    window,
                    cx,
                );
                state.replace_text_in_range(None, " after submit", window, cx);
                assert_eq!(state.value(), "before submit after submit");

                state.undo(&Undo, window, cx);
                assert_eq!(state.value(), "before submit");
                state.undo(&Undo, window, cx);
                assert_eq!(state.value(), "");
            });
        });
    }

    #[gpui::test]
    fn test_undo_manager_blur_commits_the_typing_session(cx: &mut TestAppContext) {
        let input_view = InputView::build(cx, |state| state);
        let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
        let input = input_view.input;

        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.replace_text_in_range(None, "before blur", window, cx);
                state.on_blur(window, cx);
                state.on_focus(window, cx);
                state.replace_text_in_range(None, " after focus", window, cx);
                assert_eq!(state.value(), "before blur after focus");

                state.undo(&Undo, window, cx);
                assert_eq!(state.value(), "before blur");
                state.undo(&Undo, window, cx);
                assert_eq!(state.value(), "");
            });
        });
    }

    #[gpui::test]
    fn test_undo_manager_keeps_rapid_lines_in_distinct_transactions(cx: &mut TestAppContext) {
        let input_view = InputView::build_textarea(cx, |state| state);
        let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
        let input = input_view.input;

        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                let enter = Enter {
                    secondary: false,
                    shift: false,
                };
                state.replace_text_in_range(None, "a", window, cx);
                state.enter(&enter, window, cx);
                state.replace_text_in_range(None, "b", window, cx);
                state.enter(&enter, window, cx);
                state.replace_text_in_range(None, "c", window, cx);
                assert_eq!(state.value(), "a\nb\nc");

                for expected in ["a\nb\n", "a\nb", "a\n", "a", ""] {
                    state.undo(&Undo, window, cx);
                    assert_eq!(state.value(), expected);
                }
            });
        });
    }

    #[gpui::test]
    fn test_undo_manager_coalesces_long_unicode_typing_without_a_timer(cx: &mut TestAppContext) {
        let input_view = InputView::build_textarea(cx, |state| state);
        let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
        let input = input_view.input;
        let parts = [
            "The ",
            "quick ",
            "brown fox, ",
            "你好，世界 ",
            "🦀 jumps over 13 lazy dogs.",
        ];
        let expected = parts.concat();

        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                for part in parts {
                    state.replace_text_in_range(None, part, window, cx);
                }
                assert_eq!(state.value(), expected);

                state.undo(&Undo, window, cx);
                assert_eq!(state.value(), "");
                state.redo(&Redo, window, cx);
                assert_eq!(state.value(), expected);
            });
        });
    }

    #[gpui::test]
    fn test_undo_manager_long_multiline_sequence_has_structural_boundaries(
        cx: &mut TestAppContext,
    ) {
        let input_view = InputView::build_textarea(cx, |state| state);
        let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
        let input = input_view.input;
        let enter = Enter {
            secondary: false,
            shift: false,
        };

        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                for (index, line) in [
                    "first line with punctuation!",
                    "第二行包含 Unicode 🦀",
                    "third line has several words",
                ]
                .into_iter()
                .enumerate()
                {
                    for chunk in line.split_inclusive(' ') {
                        state.replace_text_in_range(None, chunk, window, cx);
                    }
                    if index < 2 {
                        state.enter(&enter, window, cx);
                    }
                }

                assert_eq!(
                    state.value(),
                    "first line with punctuation!\n第二行包含 Unicode 🦀\nthird line has several words"
                );
                state.undo(&Undo, window, cx);
                assert_eq!(
                    state.value(),
                    "first line with punctuation!\n第二行包含 Unicode 🦀\n"
                );
                state.undo(&Undo, window, cx);
                assert_eq!(
                    state.value(),
                    "first line with punctuation!\n第二行包含 Unicode 🦀"
                );
                state.undo(&Undo, window, cx);
                assert_eq!(state.value(), "first line with punctuation!\n");
            });
        });
    }

    #[gpui::test]
    fn test_masked_input_keeps_its_value_out_of_the_clipboard(cx: &mut TestAppContext) {
        let input_view = InputView::build(cx, |state| state);
        let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
        let input = input_view.input;

        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.set_value("hunter2", window, cx);
                state.set_masked(true, window, cx);
                state.select_all(window, cx);
                cx.write_to_clipboard(ClipboardItem::new_string("sentinel".into()));

                state.copy(&Copy, window, cx);
                assert_eq!(
                    cx.read_from_clipboard().and_then(|item| item.text()),
                    Some("sentinel".to_string())
                );

                // Cut neither copies nor deletes.
                state.cut(&Cut, window, cx);
                assert_eq!(state.value(), "hunter2");
                assert_eq!(
                    cx.read_from_clipboard().and_then(|item| item.text()),
                    Some("sentinel".to_string())
                );

                // Revealing the value restores both.
                state.set_masked(false, window, cx);
                state.copy(&Copy, window, cx);
                assert_eq!(
                    cx.read_from_clipboard().and_then(|item| item.text()),
                    Some("hunter2".to_string())
                );
            });
        });
    }

    #[gpui::test]
    fn test_masked_input_collapses_word_boundaries(cx: &mut TestAppContext) {
        let input_view = InputView::build(cx, |state| state);
        let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
        let input = input_view.input;

        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.set_value("aaa bbb ccc", window, cx);
                state.set_masked(true, window, cx);
                state.set_selected_range(7..7, cx);

                // The mask hides word boundaries, so a word delete takes
                // everything before the caret and leaves the rest.
                state.delete_previous_word(&DeleteToPreviousWordStart, window, cx);
                assert_eq!(state.value(), " ccc");
                assert_eq!(state.selected_range(), 0..0);

                state.delete_next_word(&DeleteToNextWordEnd, window, cx);
                assert_eq!(state.value(), "");

                // A double click takes the whole value, not one word.
                state.set_value("aaa bbb ccc", window, cx);
                state.select_word(9, window, cx);
                assert_eq!(state.selected_range(), 0..11);

                // Unmasked, the same delete only takes one word.
                state.set_masked(false, window, cx);
                state.set_value("aaa bbb ccc", window, cx);
                state.set_selected_range(11..11, cx);
                state.delete_previous_word(&DeleteToPreviousWordStart, window, cx);
                assert_eq!(state.value(), "aaa bbb ");

                state.set_value("aaa bbb ccc", window, cx);
                state.select_word(9, window, cx);
                assert_eq!(state.selected_range(), 8..11);
            });
        });
    }

    #[gpui::test]
    fn test_masked_input_disables_the_copy_context_menu_items(cx: &mut TestAppContext) {
        let input_view = InputView::build(cx, |state| state);
        let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
        let input = input_view.input;

        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.set_value("hunter2", window, cx);
                state.select_all(window, cx);
                assert!(state.context_menu_capabilities().is_copyable());

                state.set_masked(true, window, cx);
                let capabilities = state.context_menu_capabilities();
                assert!(capabilities.is_masked());
                assert!(capabilities.has_selection());
                assert!(!capabilities.is_copyable());
            });
        });
    }

    #[gpui::test]
    fn test_undo_manager_cut_and_repeated_pastes_are_distinct_transactions(
        cx: &mut TestAppContext,
    ) {
        let input_view = InputView::build(cx, |state| state);
        let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
        let input = input_view.input;

        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.replace_text_in_range(None, "alpha beta gamma", window, cx);
                state.set_selected_range(6..10, cx);
                state.cut(&Cut, window, cx);
                assert_eq!(state.value(), "alpha  gamma");

                state.paste(&Paste, window, cx);
                state.paste(&Paste, window, cx);
                assert_eq!(state.value(), "alpha betabeta gamma");

                state.undo(&Undo, window, cx);
                assert_eq!(state.value(), "alpha beta gamma");
                state.undo(&Undo, window, cx);
                assert_eq!(state.value(), "alpha  gamma");
                state.undo(&Undo, window, cx);
                assert_eq!(state.value(), "alpha beta gamma");
            });
        });
    }

    #[gpui::test]
    fn test_delete_to_line_end_takes_the_break_after_blanks(cx: &mut TestAppContext) {
        let input_view = InputView::build_textarea(cx, |state| state);
        let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
        let input = input_view.input;

        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.set_value("a  \nb\nc d", window, cx);
                state.set_selected_range(1..1, cx);
                state.delete_to_end_of_line(&DeleteToEndOfLine, window, cx);
                assert_eq!(state.value(), "ab\nc d");
                state.set_selected_range(4..4, cx);
                state.delete_to_end_of_line(&DeleteToEndOfLine, window, cx);
                assert_eq!(state.value(), "ab\nc");
            });
        });
    }

    #[gpui::test]
    fn test_undo_manager_word_and_line_deletes_do_not_coalesce(cx: &mut TestAppContext) {
        let input_view = InputView::build_textarea(cx, |state| state);
        let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
        let input = input_view.input;

        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.set_value("one two three\nfour five", window, cx);
                state.set_selected_range(13..13, cx);
                state.delete_previous_word(&DeleteToPreviousWordStart, window, cx);
                assert_eq!(state.value(), "one two \nfour five");
                state.delete_to_end_of_line(&DeleteToEndOfLine, window, cx);
                assert_eq!(state.value(), "one two four five");

                state.undo(&Undo, window, cx);
                assert_eq!(state.value(), "one two \nfour five");
                state.undo(&Undo, window, cx);
                assert_eq!(state.value(), "one two three\nfour five");
            });
        });
    }

    #[gpui::test]
    fn test_undo_manager_multiline_replacement_is_one_atomic_transaction(cx: &mut TestAppContext) {
        let input_view = InputView::build_textarea(cx, |state| state);
        let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
        let input = input_view.input;

        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.replace_text_in_range(None, "before", window, cx);
                state.set_selected_range(0..6, cx);
                state.replace_text_in_range(None, "line one\nline two\n第三行", window, cx);
                assert_eq!(state.value(), "line one\nline two\n第三行");

                state.undo(&Undo, window, cx);
                assert_eq!(state.value(), "before");
                assert_eq!(state.selected_range(), 0..6);
                state.redo(&Redo, window, cx);
                assert_eq!(state.value(), "line one\nline two\n第三行");
            });
        });
    }

    #[gpui::test]
    fn test_undo_manager_composition_isolated_from_long_typing(cx: &mut TestAppContext) {
        let input_view = InputView::build(cx, |state| state);
        let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
        let input = input_view.input;

        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.replace_text_in_range(None, "prefix ", window, cx);
                state.replace_and_mark_text_in_range(None, "n", None, window, cx);
                state.replace_and_mark_text_in_range(None, "ni", None, window, cx);
                state.replace_and_mark_text_in_range(None, "你", None, window, cx);
                state.unmark_text(window, cx);
                state.replace_text_in_range(None, " suffix", window, cx);
                assert_eq!(state.value(), "prefix 你 suffix");

                state.undo(&Undo, window, cx);
                assert_eq!(state.value(), "prefix 你");
                state.undo(&Undo, window, cx);
                assert_eq!(state.value(), "prefix ");
                state.undo(&Undo, window, cx);
                assert_eq!(state.value(), "");
            });
        });
    }

    #[gpui::test]
    fn test_undo_manager_selected_replacement_starts_a_step(cx: &mut TestAppContext) {
        let input_view = InputView::build(cx, |state| state);
        let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
        let input = input_view.input;

        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.replace_text_in_range(None, "abc", window, cx);
                state.set_selected_range(1..2, cx);
                state.replace_text_in_range(None, "X", window, cx);
                state.replace_text_in_range(None, "z", window, cx);
                assert_eq!(state.value(), "aXzc");

                // Junction: the typing after it joins it, as IntelliJ's
                // `CommandMerger` merges typing commands by document.
                state.undo(&Undo, window, cx);
                assert_eq!(state.value(), "abc");
                state.undo(&Undo, window, cx);
                assert_eq!(state.value(), "");
            });
        });
    }

    #[gpui::test]
    fn test_number_input_leading_dot_editable(cx: &mut TestAppContext) {
        let input_view = InputView::build(cx, |state| {
            state.mask_pattern(MaskPattern::Number {
                separator: None,
                fraction: None,
            })
        });
        let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
        let input = input_view.input;

        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.replace_text_in_range(None, "1.2", window, cx);

                // Delete the integer part "1": the value keeps the leading dot
                // (".2"), not completed to "0.2", so the digits before the dot
                // stay editable.
                let range = state.range_to_utf16(&(0..1));
                state.replace_text_in_range(Some(range), "", window, cx);
                assert_eq!(state.value(), ".2");
                let cursor: Range<usize> = state.selected_range();
                assert_eq!(cursor, 0..0);

                // The user can type a new integer part.
                state.replace_text_in_range(Some(0..0), "3", window, cx);
                assert_eq!(state.value(), "3.2");
            });
        });
    }

    #[gpui::test]
    fn test_number_input_escape_invalid_text(cx: &mut TestAppContext) {
        // A pre-existing invalid text (e.g. a `default_value` that does not
        // conform) must not trap the user, the edit is allowed to fix it.
        let input_view = InputView::build(cx, |state| {
            state
                .mask_pattern(MaskPattern::Number {
                    separator: None,
                    fraction: None,
                })
                .default_value("1,234")
        });
        let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
        let input = input_view.input;

        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                // Delete the last char, the pending text "1,23" is still
                // invalid, but the edit is allowed since the old text was
                // already invalid.
                let range = state.range_to_utf16(&(4..5));
                state.replace_text_in_range(Some(range), "", window, cx);
                assert_eq!(state.value(), "1,23");

                // Once the text becomes valid, the validation works as usual.
                let range = state.range_to_utf16(&(1..2));
                state.replace_text_in_range(Some(range), "", window, cx);
                assert_eq!(state.value(), "123");
                state.replace_text_in_range(None, "a", window, cx);
                assert_eq!(state.value(), "123");
            });
        });
    }

    /// After `set_value` on a single-line input the caret sits at the end (like
    /// HTML `<input>`), yet the view is scrolled back to the start so a long
    /// value shows its beginning instead of its tail.
    #[gpui::test]
    fn test_set_value_single_line_caret_at_end_view_at_start(cx: &mut TestAppContext) {
        let input_view = InputView::build(cx, |state| state);
        let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
        let input = input_view.input;

        // Long enough to overflow any reasonable single-line input width.
        let value = format!("https://example.com/v1/users?{}", "x=1&".repeat(120));
        let len = value.len();

        // Right after `set_value`, before the next paint consumes the deferred
        // offset: caret is at the end, and the view is forced back to the start.
        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.set_value(value.clone(), window, cx);

                assert_eq!(
                    state.selected_range(),
                    len..len,
                    "single-line caret should be at the end after set_value"
                );
                assert_eq!(
                    state.deferred_scroll_offset,
                    Some(point(px(0.), px(0.))),
                    "the view should be forced back to the start"
                );
            });
        });

        // After a paint, the steady-state view stays at the start (x == 0) even
        // though the caret is at the far end.
        cx.run_until_parked();
        cx.update(|_, cx| {
            input.read_with(cx, |state, _| {
                assert!(
                    state.scroll_size.width > state.input_bounds.size.width,
                    "value must overflow the input width or this test is vacuous"
                );
                assert_eq!(
                    state.scroll_handle.offset().x,
                    px(0.),
                    "long value should display from its start, not its tail"
                );
            });
        });
    }

    /// `replace_all` on a single-line input replaces the text, puts the
    /// caret at the end, and — like `set_value` — snaps the view back to the
    /// start so a long value shows its beginning instead of its tail.
    #[gpui::test]
    fn test_replace_all_single_line(cx: &mut TestAppContext) {
        let input_view = InputView::build(cx, |state| state);
        let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
        let input = input_view.input;

        // Long enough to overflow any reasonable single-line input width.
        let value = format!("https://example.com/v1/users?{}", "x=1&".repeat(120));
        let len = value.len();

        // Right after `replace_all`, before the next paint consumes the
        // deferred offset: caret is at the end, and the view is forced back
        // to the start.
        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.set_value("hello", window, cx);
                state.replace_all(value.clone(), window, cx);
                assert_eq!(state.value(), value);
                assert_eq!(
                    state.selected_range(),
                    len..len,
                    "single-line caret should be at the end after replace_all"
                );
                assert_eq!(
                    state.scroll_handle.offset(),
                    point(px(0.), px(0.)),
                    "the scroll offset should be reset to the start"
                );
                assert_eq!(
                    state.deferred_scroll_offset,
                    Some(point(px(0.), px(0.))),
                    "single-line should set a deferred scroll offset to keep the start visible"
                );
            });
        });

        // After a paint, the steady-state view stays at the start (x == 0)
        // even though the caret is at the far end.
        cx.run_until_parked();
        cx.update(|_, cx| {
            input.read_with(cx, |state, _| {
                assert!(
                    state.scroll_size.width > state.input_bounds.size.width,
                    "value must overflow the input width or this test is vacuous"
                );
                assert_eq!(
                    state.scroll_handle.offset().x,
                    px(0.),
                    "long value should display from its start, not its tail"
                );
            });
        });
    }

    #[gpui::test]
    fn test_single_line_removes_newlines(cx: &mut TestAppContext) {
        let input_view = InputView::build(cx, |state| state.default_value("default\nvalue"));
        let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
        let input = input_view.input;

        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                assert_eq!(state.value(), "defaultvalue");

                state.set_value("first\nsecond\r\nthird\rfourth", window, cx);
                assert_eq!(state.value(), "firstsecondthirdfourth");

                state.set_value("", window, cx);
                state.insert("a\nb", window, cx);
                assert_eq!(state.value(), "ab");
            });

            cx.write_to_clipboard(ClipboardItem::new_string("a\r\nb\nc\rd".to_string()));
            input.update(cx, |state, cx| {
                state.set_value("", window, cx);
                state.paste(&Paste, window, cx);
                assert_eq!(state.value(), "abcd");
            });
        });

        cx.run_until_parked();
    }

    /// `replace_all` on a multi-line (non-code-editor) input clears the
    /// selection to `0..0` and resets the scroll offset, but does not set a
    /// deferred scroll offset (single-line only).
    #[gpui::test]
    fn test_replace_all_multi_line(cx: &mut TestAppContext) {
        let input_view = InputView::build_textarea(cx, |state| state);
        let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
        let input = input_view.input;

        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.set_value("foo\nbar", window, cx);
                state.replace_all("baz\nqux", window, cx);
                assert_eq!(state.value(), "baz\nqux");
                assert_eq!(
                    state.selected_range(),
                    0..0,
                    "multi-line selection should be cleared after replace_all"
                );
                assert_eq!(
                    state.scroll_handle.offset(),
                    point(px(0.), px(0.)),
                    "the scroll offset should be reset to the start"
                );
                assert!(
                    state.deferred_scroll_offset.is_none(),
                    "multi-line should not set a deferred scroll offset"
                );
            });
        });
    }

    /// Unlike `set_value`, `replace_all` records the change so the user can
    /// undo it back to the previous text and redo to the new text.
    #[gpui::test]
    fn test_replace_all_preserves_undo_history(cx: &mut TestAppContext) {
        let input_view = InputView::build(cx, |state| state);
        let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
        let input = input_view.input;

        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                // Seed with a value and clear history so the baseline is clean.
                state.set_value("first", window, cx);
                assert!(
                    !state.undo_manager.has_undos(),
                    "history should be empty after set_value"
                );

                // replace_all records a single undoable change.
                state.replace_all("second", window, cx);
                assert_eq!(state.value(), "second");
                assert!(
                    state.undo_manager.has_undos(),
                    "replace_all should record an undo step"
                );

                // Undo restores the previous text.
                state.undo(&Undo, window, cx);
                assert_eq!(state.value(), "first");

                // Redo reapplies the replacement.
                state.redo(&Redo, window, cx);
                assert_eq!(state.value(), "second");
            });
        });
    }

    /// `replace_all` on a code editor marks a pending update and resets LSP
    /// state, so diagnostics/completions refresh against the new text.
    #[gpui::test]
    fn test_replace_all_code_editor(cx: &mut TestAppContext) {
        let input_view = InputView::new(cx);
        let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
        let input = input_view.input;

        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                // Plant a pending-update flag and some LSP state to verify reset.
                state.set_value("select 1", window, cx);
                state._pending_update = false;

                state.replace_all("select 2", window, cx);
                assert_eq!(state.value(), "select 2");
                assert!(
                    state._pending_update,
                    "replace_all on a code editor should request a pending update"
                );
            });
        });
    }

    #[gpui::test]
    fn test_set_selected_range(cx: &mut TestAppContext) {
        let input_view = InputView::build(cx, |state| state.default_value("hello world"));
        let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
        let input = input_view.input;

        cx.update(|_, cx| {
            input.update(cx, |s, cx| {
                s.set_selected_range(0..5, cx);
                assert_eq!(s.selected_range(), 0..5);
                assert_eq!(s.selected_text().to_string(), "hello");

                s.set_selected_range(6..11, cx);
                assert_eq!(s.selected_text().to_string(), "world");

                // clamped + collapsed
                s.set_selected_range(100..100, cx);
                assert_eq!(s.selected_range(), 11..11);
            });
        });
    }

    /// A single-edit batch round-trips through undo/redo.
    #[gpui::test]
    fn test_replace_text_in_ranges_single_edit(cx: &mut TestAppContext) {
        let input_view = InputView::build_textarea(cx, |state| state.default_value("hello world"));
        let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
        let input = input_view.input;

        cx.update(|window, cx| {
            input.update(cx, |s, cx| {
                s.replace_text_in_ranges(&[(0..5, "HELLO".to_string())], window, cx);
                assert_eq!(s.value(), "HELLO world");

                s.undo(&Undo, window, cx);
                assert_eq!(s.value(), "hello world");

                s.redo(&Redo, window, cx);
                assert_eq!(s.value(), "HELLO world");
            });
        });
    }

    /// A single undo restores the exact original text and a single redo
    /// re-applies all edits, verifying the back-to-front application ordering.
    #[gpui::test]
    fn test_replace_text_in_ranges_multi_edit_transaction(cx: &mut TestAppContext) {
        let input_view = InputView::build_textarea(cx, |state| state.default_value("aaa bbb ccc"));
        let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
        let input = input_view.input;

        cx.update(|window, cx| {
            input.update(cx, |s, cx| {
                // Two edits at different positions, given in pre-edit
                // coordinates and in arbitrary (non-sorted) order.
                s.replace_text_in_ranges(
                    &[(0..3, "X".to_string()), (8..11, "Y".to_string())],
                    window,
                    cx,
                );
                assert_eq!(s.value(), "X bbb Y");

                // One collapsed cursor per edit, at the end of each inserted text.
                let cursors: Vec<usize> =
                    s.selections.iter().map(|sel| sel.cursor_offset()).collect();
                assert_eq!(cursors, vec![1, 7]);

                // The whole batch is a single undo transaction.
                assert_eq!(s.undo_manager.undo_count(), 1);

                // One undo restores the exact original text.
                s.undo(&Undo, window, cx);
                assert_eq!(s.value(), "aaa bbb ccc");

                // One redo re-applies all edits.
                s.redo(&Redo, window, cx);
                assert_eq!(s.value(), "X bbb Y");
            });
        });
    }

    /// A multi-edit change reaches the highlighter once, with every edit in
    /// application order and the text right after each, which is what the
    /// default `update_batch` replays through `update` one edit at a time.
    #[gpui::test]
    fn test_replace_text_in_ranges_drives_the_highlighter_once(cx: &mut TestAppContext) {
        use crate::input::{FoldRange, HighlightStyleResolver, InputEdit, InputHighlighter};
        use gpui::HighlightStyle;
        use std::cell::RefCell;

        struct RecordingHighlighter(Rc<RefCell<Vec<Vec<String>>>>);

        impl InputHighlighter for RecordingHighlighter {
            fn language(&self) -> SharedString {
                "recording".into()
            }

            fn update(
                &mut self,
                _: Option<InputEdit>,
                text: &Rope,
                _: bool,
                _: &mut Window,
                _: &mut Context<EditorState>,
            ) {
                self.0.borrow_mut().push(vec![text.to_string()]);
            }

            fn update_batch(
                &mut self,
                edits: &[(InputEdit, Rope)],
                _: bool,
                _: &mut Window,
                _: &mut Context<EditorState>,
            ) {
                let texts = edits.iter().map(|(_, text)| text.to_string()).collect();
                self.0.borrow_mut().push(texts);
            }

            fn styles(
                &self,
                range: &Range<usize>,
                _: &dyn HighlightStyleResolver,
            ) -> Vec<(Range<usize>, HighlightStyle)> {
                vec![(range.clone(), HighlightStyle::default())]
            }

            fn fold_ranges(&self, _: &Rope) -> Vec<FoldRange> {
                Vec::new()
            }
        }

        let updates = Rc::new(RefCell::new(Vec::new()));
        let input_view = InputView::new(cx);
        let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
        let input = input_view.input;

        cx.update(|window, cx| {
            input.update(cx, |s, cx| {
                s.set_value("aaa bbb ccc", window, cx);
                let recorded = updates.clone();
                s.set_highlighter_factory(
                    Rc::new(move |_: &str| {
                        let highlighter: Box<dyn InputHighlighter> =
                            Box::new(RecordingHighlighter(recorded.clone()));
                        Some(highlighter)
                    }),
                    cx,
                );
                s.replace_text_in_ranges(
                    &[(0..3, "X".to_string()), (8..11, "Y".to_string())],
                    window,
                    cx,
                );
            });
        });

        assert_eq!(
            *updates.borrow(),
            vec![vec!["aaa bbb Y".to_string(), "X bbb Y".to_string()]]
        );
    }

    /// An IME composition (marking then commit) undoes as a single unit.
    #[gpui::test]
    fn test_ime_composition_undoes_as_one_unit(cx: &mut TestAppContext) {
        let input_view = InputView::build_textarea(cx, |state| state.default_value(""));
        let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
        let input = input_view.input;

        cx.update(|window, cx| {
            input.update(cx, |s, cx| {
                // Simulate an IME composition: mark, refine, then commit.
                s.replace_and_mark_text_in_range(None, "n", Some(1..1), window, cx);
                s.replace_and_mark_text_in_range(None, "ni", Some(2..2), window, cx);
                s.replace_text_in_range(None, "你", window, cx);
                assert_eq!(s.value(), "你");

                // The entire composition is one undo transaction.
                assert_eq!(s.undo_manager.undo_count(), 1);

                s.undo(&Undo, window, cx);
                assert_eq!(s.value(), "");

                s.redo(&Redo, window, cx);
                assert_eq!(s.value(), "你");
            });
        });
    }

    /// A keystroke right after a committed composition must be its own undo
    /// entry, not merged into the (finalized) composition transaction.
    #[gpui::test]
    fn test_edit_after_composition_is_separate_undo(cx: &mut TestAppContext) {
        let input_view = InputView::build_textarea(cx, |state| state.default_value(""));
        let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
        let input = input_view.input;

        cx.update(|window, cx| {
            input.update(cx, |s, cx| {
                s.replace_and_mark_text_in_range(None, "n", Some(1..1), window, cx);
                s.replace_text_in_range(None, "你", window, cx);
                assert_eq!(s.value(), "你");
                assert_eq!(s.undo_manager.undo_count(), 1);

                // Typing after the commit is a distinct transaction.
                s.replace_text_in_range(None, "x", window, cx);
                assert_eq!(s.value(), "你x");
                assert_eq!(s.undo_manager.undo_count(), 2);

                s.undo(&Undo, window, cx);
                assert_eq!(s.value(), "你");
                s.undo(&Undo, window, cx);
                assert_eq!(s.value(), "");
            });
        });
    }

    /// Canceling a composition via `unmark_text` closes its transaction so it
    /// does not leak and swallow a later edit.
    #[gpui::test]
    fn test_composition_cancel_via_unmark_does_not_leak(cx: &mut TestAppContext) {
        let input_view = InputView::build_textarea(cx, |state| state.default_value(""));
        let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
        let input = input_view.input;

        cx.update(|window, cx| {
            input.update(cx, |s, cx| {
                // Start a composition, then cancel it via unmark.
                s.replace_and_mark_text_in_range(None, "n", Some(1..1), window, cx);
                s.unmark_text(window, cx);
                let after_cancel = s.undo_manager.undo_count();

                // A later edit is recorded independently.
                s.replace_text_in_range(None, "x", window, cx);
                assert_eq!(s.undo_manager.undo_count(), after_cancel + 1);
            });
        });
    }

    #[gpui::test]
    fn test_set_selected_range_clips_to_utf8_boundaries(cx: &mut TestAppContext) {
        let input_view = InputView::build(cx, |state| state.default_value("éx"));
        let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
        let input = input_view.input;

        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.set_selected_range(0..1, cx);
                assert_eq!(state.selected_range(), 0..2);
                state.copy(&Copy, window, cx);

                state.set_selected_range(1..1, cx);
                assert_eq!(state.selected_range(), 0..0);
            });
        });
    }

    #[gpui::test]
    fn test_ime_selection_is_relative_to_replacement_start(cx: &mut TestAppContext) {
        let input_view = InputView::build(cx, |state| state.default_value("你好 "));
        let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
        let input = input_view.input;

        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.set_selected_range(7..7, cx);
                state.replace_and_mark_text_in_range(None, "s", Some(1..1), window, cx);
                state.replace_and_mark_text_in_range(None, "sh", Some(2..2), window, cx);

                assert_eq!(state.value(), "你好 sh");
                assert_eq!(state.selected_range(), 9..9);
                assert_eq!(state.ime_marked_range, Some((7..9).into()));
            });
        });
    }

    #[gpui::test]
    fn test_undo_manager_composition_is_one_undo_group(cx: &mut TestAppContext) {
        let input_view = InputView::build(cx, |state| state);
        let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
        let input = input_view.input;

        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.set_value("a", window, cx);
                state.replace_and_mark_text_in_range(None, "s", None, window, cx);
                state.replace_and_mark_text_in_range(None, "sh", None, window, cx);
                state.replace_text_in_range(None, "是", window, cx);
                assert_eq!(state.value(), "a是");

                state.undo(&Undo, window, cx);
                assert_eq!(state.value(), "a");
                state.redo(&Redo, window, cx);
                assert_eq!(state.value(), "a是");
            });
        });
    }

    #[gpui::test]
    fn test_undo_manager_consecutive_compositions_are_separate_groups(cx: &mut TestAppContext) {
        let input_view = InputView::build(cx, |state| state);
        let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
        let input = input_view.input;

        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                // First composition: "jin" -> "今天"
                state.replace_and_mark_text_in_range(None, "j", None, window, cx);
                state.replace_and_mark_text_in_range(None, "jin", None, window, cx);
                state.replace_text_in_range(None, "今天", window, cx);
                // Second composition: "wo" -> "我们"
                state.replace_and_mark_text_in_range(None, "w", None, window, cx);
                state.replace_and_mark_text_in_range(None, "wo", None, window, cx);
                state.replace_text_in_range(None, "我们", window, cx);
                assert_eq!(state.value(), "今天我们");
                assert_eq!(state.selected_range(), 12..12);

                state.undo(&Undo, window, cx);
                assert_eq!(state.value(), "今天");
                assert_eq!(state.selected_range(), 6..6);

                state.undo(&Undo, window, cx);
                assert_eq!(state.value(), "");
                assert_eq!(state.selected_range(), 0..0);

                state.redo(&Redo, window, cx);
                assert_eq!(state.value(), "今天");
                assert_eq!(state.selected_range(), 6..6);

                state.redo(&Redo, window, cx);
                assert_eq!(state.value(), "今天我们");
                assert_eq!(state.selected_range(), 12..12);
            });
        });
    }

    #[gpui::test]
    fn test_undo_manager_typing_after_composition_is_a_separate_group(cx: &mut TestAppContext) {
        let input_view = InputView::build(cx, |state| state);
        let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
        let input = input_view.input;

        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.replace_and_mark_text_in_range(None, "n", None, window, cx);
                state.replace_text_in_range(None, "你", window, cx);
                state.undo_manager.set_pending_intent(EditIntent::Typing);
                state.replace_text_in_range(None, "a", window, cx);
                state.undo_manager.set_pending_intent(EditIntent::Typing);
                state.replace_text_in_range(None, "b", window, cx);
                assert_eq!(state.value(), "你ab");

                state.undo(&Undo, window, cx);
                assert_eq!(state.value(), "你");

                state.undo(&Undo, window, cx);
                assert_eq!(state.value(), "");
            });
        });
    }

    #[gpui::test]
    fn test_undo_manager_composition_cancel_leaves_no_entry(cx: &mut TestAppContext) {
        let input_view = InputView::build(cx, |state| state);
        let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
        let input = input_view.input;

        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.set_value("a", window, cx);
                state.replace_and_mark_text_in_range(None, "s", None, window, cx);
                state.replace_and_mark_text_in_range(None, "", None, window, cx);

                assert_eq!(state.value(), "a");
                assert!(!state.undo_manager.has_undos());
            });
        });
    }

    /// The macOS Korean IME rewrites the character it just inserted.
    #[gpui::test]
    fn test_undo_manager_ime_rewrites_of_typed_char_are_one_group(cx: &mut TestAppContext) {
        let input_view = InputView::build(cx, |state| state);
        let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
        let input = input_view.input;

        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.set_value("é ", window, cx);
                state.set_selected_range(3..3, cx);
                // g k s r m f: "ㅎ" -> "하" -> "한", then "ㄱ" -> "그" -> "글"
                state.replace_text_in_range(None, "ㅎ", window, cx);
                state.replace_text_in_range(Some(2..3), "하", window, cx);
                state.replace_text_in_range(Some(2..3), "한", window, cx);
                state.replace_text_in_range(None, "ㄱ", window, cx);
                state.replace_text_in_range(Some(3..4), "그", window, cx);
                state.replace_text_in_range(Some(3..4), "글", window, cx);
                assert_eq!(state.value(), "é 한글");
                assert_eq!(state.undo_manager.undo_count(), 1);

                state.undo(&Undo, window, cx);
                assert_eq!(state.value(), "é ");
                assert_eq!(state.selected_range(), 3..3);

                state.redo(&Redo, window, cx);
                assert_eq!(state.value(), "é 한글");
                assert_eq!(state.selected_range(), 9..9);
            });
        });
    }

    #[gpui::test]
    fn test_undo_manager_rewrite_after_cursor_movement_is_separate(cx: &mut TestAppContext) {
        let input_view = InputView::build(cx, |state| state);
        let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
        let input = input_view.input;

        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.replace_text_in_range(None, "c", window, cx);
                state.replace_text_in_range(None, "e", window, cx);
                state.left(&MoveLeft, window, cx);
                state.right(&MoveRight, window, cx);
                state.replace_text_in_range(Some(1..2), "é", window, cx);
                assert_eq!(state.value(), "cé");

                state.undo(&Undo, window, cx);
                assert_eq!(state.value(), "ce");
                state.undo(&Undo, window, cx);
                assert_eq!(state.value(), "");
            });
        });
    }

    #[gpui::test]
    fn test_undo_manager_selection_restored_by_undo_and_redo(cx: &mut TestAppContext) {
        let input_view = InputView::build(cx, |state| state);
        let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
        let input = input_view.input;

        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.set_value("abc", window, cx);
                state.set_selected_range(1..2, cx);
                state.replace_text_in_range(None, "X", window, cx);

                state.undo(&Undo, window, cx);
                assert_eq!(state.value(), "abc");
                assert_eq!(state.selected_range(), 1..2);

                state.redo(&Redo, window, cx);
                assert_eq!(state.value(), "aXc");
                assert_eq!(state.selected_range(), 2..2);
            });
        });
    }

    #[gpui::test]
    fn test_undo_manager_forward_delete_restores_cursor(cx: &mut TestAppContext) {
        let input_view = InputView::build(cx, |state| state);
        let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
        let input = input_view.input;

        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.set_value("abc", window, cx);
                state.set_selected_range(1..1, cx);
                state.delete(&Delete, window, cx);

                state.undo(&Undo, window, cx);
                assert_eq!(state.value(), "abc");
                assert_eq!(state.selected_range(), 1..1);
            });
        });
    }

    #[gpui::test]
    fn test_undo_manager_selection_movement_preserves_redo(cx: &mut TestAppContext) {
        let input_view = InputView::build(cx, |state| state);
        let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
        let input = input_view.input;

        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.replace_text_in_range(None, "ab", window, cx);
                state.undo(&Undo, window, cx);
                state.set_selected_range(0..0, cx);
                state.redo(&Redo, window, cx);
                assert_eq!(state.value(), "ab");

                state.undo(&Undo, window, cx);
                state.replace_text_in_range(None, "x", window, cx);
                state.redo(&Redo, window, cx);
                assert_eq!(state.value(), "x");
            });
        });
    }

    #[gpui::test]
    fn test_undo_manager_noop_edit_preserves_redo(cx: &mut TestAppContext) {
        let input_view = InputView::build(cx, |state| state);
        let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
        let input = input_view.input;

        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.replace_text_in_range(None, "a", window, cx);
                state.move_to(0, None, cx);
                state.replace_text_in_range(None, "", window, cx);
                state.undo(&Undo, window, cx);
                assert_eq!(state.value(), "");
                state.redo(&Redo, window, cx);
                assert_eq!(state.value(), "a");
                assert_eq!(state.cursor(), 1);
            });
        });
    }

    #[gpui::test]
    fn test_cursor_round_trip_stops_typing_coalescing(cx: &mut TestAppContext) {
        let input_view = InputView::build(cx, |state| state);
        let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
        let input = input_view.input;

        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.replace_text_in_range(None, "a", window, cx);
                state.left(&MoveLeft, window, cx);
                state.right(&MoveRight, window, cx);
                state.replace_text_in_range(None, "b", window, cx);

                state.undo(&Undo, window, cx);
                assert_eq!(state.value(), "a");
                state.undo(&Undo, window, cx);
                assert_eq!(state.value(), "");
            });
        });
    }

    #[gpui::test]
    fn test_undo_manager_noop_edit_breaks_coalescing_without_clearing_history(
        cx: &mut TestAppContext,
    ) {
        let input_view = InputView::build(cx, |state| state);
        let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
        let input = input_view.input;

        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.replace_text_in_range(None, "alpha", window, cx);
                state.replace_text_in_range(None, "", window, cx);
                state.replace_text_in_range(None, "beta", window, cx);
                assert_eq!(state.value(), "alphabeta");

                state.undo(&Undo, window, cx);
                assert_eq!(state.value(), "alpha");
                state.undo(&Undo, window, cx);
                assert_eq!(state.value(), "");
            });
        });
    }

    #[gpui::test]
    fn test_undo_manager_masked_redo_restores_actual_cursor(cx: &mut TestAppContext) {
        let input_view = InputView::build(cx, |state| {
            state.mask_pattern(MaskPattern::Number {
                separator: Some(','),
                fraction: None,
            })
        });
        let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
        let input = input_view.input;

        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.set_value("12345", window, cx);
                state.set_selected_range(2..2, cx);
                state.replace_text_in_range(None, "9", window, cx);
                let selection_after_edit = state.selected_range();
                assert_ne!(selection_after_edit.end, state.value().len());

                state.undo(&Undo, window, cx);
                state.redo(&Redo, window, cx);
                assert_eq!(state.selected_range(), selection_after_edit);
            });
        });
    }

    /// Unfolding at a position opens exactly the folds hiding it.
    ///
    /// A fold keeps its own first and last line visible, so a position on
    /// either of them opens nothing (Junction: unless it collapses into a
    /// placeholder, which hides its last line and the rest of its first). Nested folds all open at once, sibling
    /// folds stay closed, and the opened ranges stay fold candidates.
    #[gpui::test]
    fn test_unfold_at(cx: &mut TestAppContext) {
        use crate::input::{FoldRange, Position};

        let view = InputView::<EditorMode>::new(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        let input = view.input;

        // An outer fold over lines 0..=5, a fold nested inside it, and a
        // sibling fold that must never be touched.
        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.set_value("a\nb\nc\nd\ne\nf\ng\nh\ni\nj\nk\nl", window, cx);
                state.apply_highlighter_fold_candidates(
                    vec![
                        FoldRange::new(0, 5),
                        FoldRange::new(2, 4),
                        FoldRange::new(7, 10),
                    ],
                    cx,
                );
                state.display_map.set_folded(0, true);
                state.display_map.set_folded(2, true);
                state.display_map.set_folded(7, true);
            });
        });

        // The outer fold's own first and last line stay visible, so neither
        // position opens anything.
        for line in [0, 5] {
            cx.update(|_, cx| {
                input.update(cx, |state, cx| {
                    assert!(!state.display_map.is_buffer_line_hidden(line));
                    assert!(!state.unfold_at(Position::new(line as u32, 0), cx));
                });
                input.read_with(cx, |state, _| {
                    assert!(state.display_map.is_folded_at(0));
                    assert!(state.display_map.is_folded_at(2));
                    assert!(state.display_map.is_folded_at(7));
                });
            });
        }

        // Line 3 is hidden by both the outer and the nested fold, so both
        // open; the sibling fold does not.
        cx.update(|_, cx| {
            input.update(cx, |state, cx| {
                assert!(state.unfold_at(Position::new(3, 0), cx));
            });
            input.read_with(cx, |state, _| {
                assert!(!state.display_map.is_buffer_line_hidden(3));
                assert!(!state.display_map.is_folded_at(0));
                assert!(!state.display_map.is_folded_at(2));
                assert!(state.display_map.is_folded_at(7));
                // The opened ranges are still candidates for refolding.
                assert!(state.display_map.is_fold_candidate(0));
                assert!(state.display_map.is_fold_candidate(2));
            });
        });

        // Nothing is hidden there any more, so a second call is a no-op.
        cx.update(|_, cx| {
            input.update(cx, |state, cx| {
                assert!(!state.unfold_at(Position::new(3, 0), cx));
            });
        });
    }

    /// `//region Name` … `//endregion` folds like IntelliJ's custom regions:
    /// found in the text without the syntax tree, collapsed into the name,
    /// and looked for again when an edit changes them.
    #[gpui::test]
    fn test_custom_regions_fold_into_their_names(cx: &mut TestAppContext) {
        use crate::input::FoldRange;

        let view = InputView::<EditorMode>::new(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        let input = view.input;
        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.set_value("class A {\n    //region Getters\n    fun a() = 1\n    //endregion\n}", window, cx);
                state.apply_highlighter_fold_candidates(Vec::new(), cx);
                assert!(state.display_map.is_fold_candidate(1));
                state.display_map.set_folded(1, true);
                assert!(state.display_map.is_buffer_line_hidden(2));
                assert!(state.display_map.is_buffer_line_hidden(3));
                let (fold, placeholder) = state.display_map.collapsed_fold_at(1).unwrap();
                assert_eq!(placeholder.label(&state.text, &fold, true), "Getters");
                assert_eq!(state.display_map.collapsed_span(&fold, &placeholder), 14..62);

                // A new region in an edit is found without the syntax tree.
                state.display_map.set_folded(1, false);
                let end = state.text.len() - 1;
                state.replace_text_in_range_silent(Some(state.range_to_utf16(&(end..end))), "    //region B\n    //endregion\n", window, cx);
                let text = state.text.clone();
                state.display_map.update_fold_candidates_for_edit(|_, _| Vec::new(), end..text.len() - 1, &text);
                assert!(state.display_map.is_fold_candidate(1));
                assert!(state.display_map.is_fold_candidate(4));

                // Uncommenting the first region's closing line drops the
                // region, though the edit is not on its first line.
                let at = text.line_start_offset(3) + 4;
                state.replace_text_in_range_silent(Some(state.range_to_utf16(&(at..at + 2))), "", window, cx);
                let text = state.text.clone();
                state.display_map.update_fold_candidates_for_edit(|_, _| Vec::new(), at..at, &text);
                assert_eq!(state.display_map.fold_candidates(), &[FoldRange::new(4, 5)]);
            });
        });
    }

    #[gpui::test]
    fn test_unfold_line_opens_folds_touching_it(cx: &mut TestAppContext) {
        use crate::input::FoldRange;

        let view = InputView::<EditorMode>::new(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        let input = view.input;
        // Two bodies collapsed into `{...}`, and a fold with no placeholder.
        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.set_value("fun a() {\n  x\n}\nfun b() {\n  y\n}\nq\nr\ns\nt", window, cx);
                state.apply_highlighter_fold_candidates(
                    vec![FoldRange::new(0, 2), FoldRange::new(3, 5), FoldRange::new(6, 8)],
                    cx,
                );
                for line in [0, 3, 6] {
                    state.display_map.set_folded(line, true);
                }
            });
        });
        cx.update(|_, cx| {
            input.update(cx, |state, cx| {
                // The declaration's own line opens its body, and nothing else.
                assert!(state.unfold_line(0, cx));
                assert!(!state.display_map.is_folded_at(0));
                assert!(state.display_map.is_folded_at(3));
                // The line after the closing brace touches no fold.
                assert!(!state.unfold_line(9, cx));
                // A fold without a placeholder keeps its first line in view.
                assert!(!state.unfold_line(6, cx));
                assert!(state.display_map.is_folded_at(6));
                assert!(state.unfold_line(7, cx));
                assert!(!state.display_map.is_folded_at(6));
                // The closing brace's line, part of the placeholder, opens it.
                assert!(state.unfold_line(5, cx));
                assert!(!state.display_map.is_folded_at(3));
                assert!(!state.unfold_line(42, cx));
            });
        });
    }

    /// Losing focus hides the hover popover but keeps the decorations.
    ///
    /// Both used to be dropped by one call, so clicking away threw away
    /// decorations the application had installed and never asked to remove.
    #[gpui::test]
    fn test_blur_keeps_decorations(cx: &mut TestAppContext) {
        let view = InputView::<EditorMode>::new(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        let input = view.input;

        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.set_value("select 1", window, cx);
                let _collection = state.create_decorations_collection(
                    vec![crate::input::TextDecoration::new(
                        0..6,
                        gpui::HighlightStyle {
                            font_weight: Some(gpui::FontWeight::BOLD),
                            ..Default::default()
                        },
                    )],
                    cx,
                );
                state.present_hover(
                    0..6,
                    lsp_types::Hover {
                        contents: lsp_types::HoverContents::Scalar(
                            lsp_types::MarkedString::String("docs".into()),
                        ),
                        range: None,
                    },
                    cx,
                );
                assert!(state.hover_popover().is_some());

                state.on_blur(window, cx);

                assert!(
                    state.hover_popover().is_none(),
                    "blur should hide the hover popover"
                );
                let decorations = state.extras.decoration_layers();
                assert!(
                    decorations.iter().any(|layer| !layer.is_empty()),
                    "blur must not discard decorations"
                );
            });
        });
    }

    /// The mode marker is the only source of truth for the kind of input.
    ///
    /// An auto-growing textarea capped at one row used to report itself as
    /// single-line, because the answer was derived from the row counts.
    #[gpui::test]
    fn test_kind_does_not_follow_the_row_count(cx: &mut TestAppContext) {
        let view = InputView::build_textarea(cx, |state| state.auto_grow(1, 1));
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        view.input.read_with(&mut cx, |state, _| {
            assert!(state.is_multi_line());
            assert!(!state.is_single_line());
            assert!(!state.is_code_editor());
        });
    }

    /// Soft wrap is on by default, for every mode that can wrap.
    ///
    /// The default lives in the shared constructor, where a mode-specific
    /// `new` can silently fail to restore it; this pins it down.
    #[gpui::test]
    fn test_soft_wrap_is_enabled_by_default(cx: &mut TestAppContext) {
        let textarea = InputView::build_textarea(cx, |state| state);
        let mut textarea_cx = VisualTestContext::from_window(textarea.window_handle.into(), cx);
        textarea
            .input
            .read_with(&mut textarea_cx, |state, _| assert!(state.soft_wrap));

        let editor = InputView::<EditorMode>::new(cx);
        let mut editor_cx = VisualTestContext::from_window(editor.window_handle.into(), cx);
        editor
            .input
            .read_with(&mut editor_cx, |state, _| assert!(state.soft_wrap));
    }

    /// Parse a cursor spec into `(text, cursor_offsets)`. Non-empty lines are
    /// joined with `\n` plus a trailing `\n`. `|` marks a cursor. Leading
    /// whitespace is kept, so a spec can express indentation.
    fn parse_cursor_spec(input: &str) -> (String, Vec<usize>) {
        let mut full_text = String::new();
        let mut cursor_offsets = Vec::new();
        let non_empty_lines: Vec<&str> = input.lines().filter(|l| !l.is_empty()).collect();

        for (line_idx, line) in non_empty_lines.iter().enumerate() {
            let mut positions = Vec::new();
            let mut text = String::new();
            for ch in line.chars() {
                if ch == '|' {
                    positions.push(text.len());
                } else {
                    text.push(ch);
                }
            }

            if line_idx > 0 {
                full_text.push('\n');
            }
            let line_start = full_text.len();
            for pos in positions {
                cursor_offsets.push(line_start + pos);
            }
            full_text.push_str(&text);
        }
        full_text.push('\n');

        (full_text, cursor_offsets)
    }

    /// Build a multi-line input for multi-cursor tests.
    fn multi_line(cx: &mut TestAppContext) -> InputView<TextareaMode> {
        InputView::build_textarea(cx, |state| state)
    }

    /// Set the text and cursor positions from a spec (see [`parse_cursor_spec`]).
    fn setup_cursors<M: InputModeKind>(
        cx: &mut VisualTestContext,
        input: &Entity<InputBaseState<M>>,
        spec: &str,
    ) {
        let (full_text, offsets) = parse_cursor_spec(spec);
        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.set_value(&full_text, window, cx);
                let selections = offsets
                    .into_iter()
                    .map(|offset| {
                        CursorSelection::new(state.selections.generate_id(), offset, offset)
                    })
                    .collect();
                state.selections.replace_all(selections);
                cx.notify();
            });
        });
    }

    /// Assert the text and cursor positions match a spec.
    #[track_caller]
    fn assert_cursors<M: InputModeKind>(
        cx: &mut VisualTestContext,
        input: &Entity<InputBaseState<M>>,
        spec: &str,
    ) {
        let (expected_text, mut expected_cursors) = parse_cursor_spec(spec);
        expected_cursors.sort();

        let (actual_text, mut actual_cursors) = input.read_with(cx, |state, _| {
            (
                state.text.to_string(),
                state
                    .selections
                    .iter()
                    .map(|s| s.cursor_offset())
                    .collect::<Vec<_>>(),
            )
        });
        actual_cursors.sort();

        assert_eq!(
            actual_text, expected_text,
            "Text mismatch:\nExpected: {expected_text:?}\nActual:   {actual_text:?}"
        );
        assert_eq!(
            actual_cursors, expected_cursors,
            "Cursor mismatch:\nExpected: {expected_cursors:?}\nActual:   {actual_cursors:?}"
        );
    }

    /// Junction: answers every lookup with one definition.
    struct OneDefinition;

    impl crate::input::DefinitionProvider for OneDefinition {
        fn definitions(
            &self,
            _: &Rope,
            _: usize,
            _: &mut Window,
            _: &mut gpui::App,
        ) -> gpui::Task<anyhow::Result<Vec<lsp_types::LocationLink>>> {
            gpui::Task::ready(Ok(vec![lsp_types::LocationLink {
                origin_selection_range: None,
                target_uri: "file:///tmp/definition.rs".parse().unwrap(),
                target_range: Default::default(),
                target_selection_range: Default::default(),
            }]))
        }
    }

    /// Junction: Ctrl+click needs no hover link first, and a Ctrl-hover's
    /// lookup survives the hover popup closing for the held modifier.
    #[gpui::test]
    fn test_ctrl_click_goes_to_the_definition(cx: &mut TestAppContext) {
        cx.update(crate::init);
        let view = InputView::<EditorMode>::new(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        let shown = Rc::new(Cell::new(0));
        let count = shown.clone();
        cx.update(|window, cx| {
            view.input.update(cx, |state, cx| {
                state.lsp_mut().definition_provider = Some(Rc::new(OneDefinition));
                state.lsp_mut().show_document = Some(Rc::new(move |_, _, _| {
                    count.set(count.get() + 1);
                    true
                }));
                state.focus(window, cx);
            });
        });
        setup_cursors(&mut cx, &view.input, "|abcd efgh");
        let at = view.input.read_with(&cx, |state, _| {
            let layout = state.last_layout.as_ref().unwrap();
            let local = layout.lines[0]
                .position_for_index(6, layout, false)
                .unwrap();
            state.last_bounds.unwrap().origin
                + point(
                    layout.line_number_width + local.x + px(0.5),
                    layout.line_height * 0.5,
                )
        });
        let ctrl = gpui::Modifiers::secondary_key();

        cx.simulate_mouse_down(at, MouseButton::Left, ctrl);
        cx.simulate_mouse_up(at, MouseButton::Left, ctrl);
        cx.run_until_parked();
        assert_eq!(shown.get(), 1);
        view.input
            .read_with(&cx, |state, _| assert_eq!(state.cursor(), 6));

        cx.simulate_mouse_move(at, None, ctrl);
        cx.run_until_parked();
        view.input.read_with(&cx, |state, _| {
            assert!(!state.extras.hover_definition.is_empty());
        });
    }

    #[gpui::test]
    fn test_alt_drag_selects_a_block_and_replaces_each_row(cx: &mut TestAppContext) {
        cx.update(crate::init);
        let view = InputView::<EditorMode>::new(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        // Junction: Alt+Shift+drag adds a caret and selects from it
        // (IntelliJ's EditorAddOrRemoveCaret), not a block.
        for modifiers in [
            gpui::Modifiers {
                alt: true,
                ..Default::default()
            },
            #[cfg(target_os = "linux")]
            gpui::Modifiers {
                alt: true,
                control: true,
                ..Default::default()
            },
        ] {
            setup_cursors(&mut cx, &view.input, "|abcd\nabcd\nabcd");
            cx.update(|window, cx| {
                view.input.update(cx, |state, cx| state.focus(window, cx));
            });
            let (start, end) = view.input.read_with(&cx, |state, _| {
                let layout = state.last_layout.as_ref().unwrap();
                let origin = state.last_bounds.unwrap().origin;
                let position = |row: usize, col| {
                    let local = layout.lines[row]
                        .position_for_index(col, layout, false)
                        .unwrap();
                    origin
                        + point(
                            layout.line_number_width + local.x,
                            layout.line_height * (row as f32 + 0.5),
                        )
                };
                (position(0, 1), position(2, 3))
            });
            // Land inside the third column instead of exactly on its trailing
            // glyph boundary, where pixel rounding can select the next column.
            let end = point(end.x - px(0.5), end.y);
            // A cached Ctrl-hover definition must not steal a column gesture.
            cx.update(|_, cx| {
                view.input.update(cx, |state, _| {
                    state.extras.hover_definition.update(
                        0..4,
                        vec![lsp_types::LocationLink {
                            origin_selection_range: None,
                            target_uri: "file:///tmp/column-selection.rs".parse().unwrap(),
                            target_range: Default::default(),
                            target_selection_range: Default::default(),
                        }],
                    );
                });
            });
            cx.simulate_mouse_down(start, MouseButton::Left, modifiers);
            cx.simulate_mouse_move(end, MouseButton::Left, modifiers);
            cx.simulate_mouse_up(end, MouseButton::Left, modifiers);
            view.input.read_with(&cx, |state, _| {
                let ranges: Vec<_> = state
                    .selections
                    .iter()
                    .map(|sel| sel.start..sel.end)
                    .collect();
                assert_eq!(ranges, vec![1..3, 6..8, 11..13]);
            });
            // Moving after release must leave the block intact.
            cx.simulate_mouse_move(start, None, modifiers);
            cx.simulate_keystrokes("x");
            assert_cursors(&mut cx, &view.input, "ax|d\nax|d\nax|d");
        }
    }

    #[gpui::test]
    fn test_alt_drag_extends_upward_from_an_existing_cursor(cx: &mut TestAppContext) {
        cx.update(crate::init);
        let view = InputView::<EditorMode>::new(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        setup_cursors(&mut cx, &view.input, "abcd\nabcd\na|bcd");
        cx.update(|window, cx| {
            view.input.update(cx, |state, cx| state.focus(window, cx));
        });
        let (start, end) = view.input.read_with(&cx, |state, _| {
            let layout = state.last_layout.as_ref().unwrap();
            let origin = state.last_bounds.unwrap().origin;
            let local = layout.lines[0]
                .position_for_index(1, layout, false)
                .unwrap();
            let x = layout.line_number_width + local.x;
            (
                origin + point(x, layout.line_height * 2.5),
                origin + point(x, layout.line_height * 0.5),
            )
        });
        let modifiers = gpui::Modifiers {
            alt: true,
            ..Default::default()
        };
        cx.simulate_mouse_down(start, MouseButton::Left, modifiers);
        cx.simulate_mouse_move(end, MouseButton::Left, modifiers);
        cx.simulate_mouse_up(end, MouseButton::Left, modifiers);
        assert_cursors(&mut cx, &view.input, "a|bcd\na|bcd\na|bcd");
    }

    #[gpui::test]
    fn test_alt_drag_over_a_short_row_keeps_the_block_width(cx: &mut TestAppContext) {
        cx.update(crate::init);
        let view = InputView::<EditorMode>::new(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        setup_cursors(&mut cx, &view.input, "abcdef\nab\nabcdef");
        cx.update(|window, cx| {
            view.input.update(cx, |state, cx| state.focus(window, cx));
        });
        // Drag from row 0 column 1 down to row 1, at the x of row 0's column 5. Row 1
        // only has two characters, so the pointer ends past its end.
        let (start, end) = view.input.read_with(&cx, |state, _| {
            let layout = state.last_layout.as_ref().unwrap();
            let origin = state.last_bounds.unwrap().origin;
            let x_of = |index| {
                layout.line_number_width
                    + layout.lines[0]
                        .position_for_index(index, layout, false)
                        .unwrap()
                        .x
            };
            (
                origin + point(x_of(1), layout.line_height * 0.5),
                origin + point(x_of(5), layout.line_height * 1.5),
            )
        });
        let modifiers = gpui::Modifiers {
            alt: true,
            ..Default::default()
        };
        cx.simulate_mouse_down(start, MouseButton::Left, modifiers);
        cx.simulate_mouse_move(end, MouseButton::Left, modifiers);
        cx.simulate_mouse_up(end, MouseButton::Left, modifiers);

        // The short row is clipped to its own end; the long row keeps the full span.
        view.input.read_with(&cx, |state, _| {
            let ranges: Vec<_> = state.selections.iter().map(|s| (s.start, s.end)).collect();
            assert_eq!(ranges, vec![(1, 5), (8, 9)]);
        });
    }

    #[gpui::test]
    fn test_alt_mouse_release_outside_editor_ends_column_selection(cx: &mut TestAppContext) {
        cx.update(crate::init);
        let view = InputView::<EditorMode>::new(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        setup_cursors(&mut cx, &view.input, "|abcd\nabcd");
        let position = view.input.read_with(&cx, |state, _| {
            let layout = state.last_layout.as_ref().unwrap();
            state.last_bounds.unwrap().origin
                + point(layout.line_number_width + px(2.), layout.line_height * 0.5)
        });
        let modifiers = gpui::Modifiers {
            alt: true,
            ..Default::default()
        };
        cx.simulate_mouse_down(position, MouseButton::Left, modifiers);
        cx.simulate_mouse_up(point(px(-100.), px(-100.)), MouseButton::Left, modifiers);
        view.input.read_with(&cx, |state, _| {
            assert!(!state.selecting);
            assert!(state.column_select_start.is_none());
        });
    }

    #[gpui::test]
    fn test_consumed_keystrokes_keep_cursor_visible(cx: &mut TestAppContext) {
        let view = InputView::<EditorMode>::new(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        setup_cursors(&mut cx, &view.input, "a|b");
        cx.update(|window, cx| {
            view.input.update(cx, |state, cx| {
                state.focus(window, cx);
                state.pause_blink_cursor(cx);
            });
        });
        cx.run_until_parked();
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(300));
        cx.run_until_parked();
        view.input.read_with(&cx, |state, cx| {
            assert!(!state.blink_cursor.read(cx).visible());
        });
        // Copy consumes its shortcut without editing text or moving selections.
        for _ in 0..5 {
            #[cfg(target_os = "macos")]
            cx.simulate_keystrokes("cmd-c");
            #[cfg(not(target_os = "macos"))]
            cx.simulate_keystrokes("ctrl-c");
            cx.run_until_parked();
            cx.executor()
                .advance_clock(std::time::Duration::from_millis(200));
            cx.run_until_parked();
            view.input.read_with(&cx, |state, cx| {
                assert!(state.blink_cursor.read(cx).visible());
            });
        }
    }

    #[gpui::test]
    fn test_multi_cursor_actions_reveal_hidden_carets(cx: &mut TestAppContext) {
        let view = InputView::<EditorMode>::new(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        setup_cursors(&mut cx, &view.input, "ab\na|b\nab");
        // Start each action in the hidden phase without depending on a
        // key-down listener: actions and text input also arrive directly.
        for action in 0..6 {
            cx.update(|_, cx| {
                view.input.update(cx, |state, cx| {
                    state.blink_cursor = cx.new(|_| BlinkCursor::new());
                    state.blink_cursor.update(cx, |cursor, cx| cursor.start(cx));
                });
            });
            cx.run_until_parked();
            cx.executor()
                .advance_clock(std::time::Duration::from_millis(500));
            cx.run_until_parked();
            view.input.read_with(&cx, |state, cx| {
                assert!(!state.blink_cursor.read(cx).visible(), "action {action}");
            });

            cx.update(|window, cx| {
                view.input.update(cx, |state, cx| {
                    match action {
                        0 => state.add_cursor_above(&AddCursorAbove, window, cx),
                        1 => state.add_cursor_below(&AddCursorBelow, window, cx),
                        2 => state.select_up(&SelectUp, window, cx),
                        3 => state.select_down(&SelectDown, window, cx),
                        4 => state.replace_text_in_range(None, "x", window, cx),
                        _ => state.backspace(&Backspace, window, cx),
                    }
                    assert!(state.blink_cursor.read(cx).visible(), "action {action}");
                });
            });
        }
    }

    #[gpui::test]
    fn test_multi_cursor_keyboard_dispatch(cx: &mut TestAppContext) {
        let view = InputView::<EditorMode>::new(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        setup_cursors(&mut cx, &view.input, "ab\na|b\nab");
        cx.update(|window, cx| {
            view.input.update(cx, |state, cx| state.focus(window, cx));
        });
        #[cfg(target_os = "macos")]
        cx.simulate_keystrokes("cmd-alt-up");
        #[cfg(target_os = "windows")]
        cx.simulate_keystrokes("ctrl-alt-up");
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        cx.simulate_keystrokes("alt-shift-up");
        view.input
            .read_with(&cx, |state, _| assert_eq!(state.selections.len(), 2));
        #[cfg(target_os = "macos")]
        cx.simulate_keystrokes("cmd-alt-down");
        #[cfg(target_os = "windows")]
        cx.simulate_keystrokes("ctrl-alt-down");
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        cx.simulate_keystrokes("alt-shift-down");
        view.input
            .read_with(&cx, |state, _| assert_eq!(state.selections.len(), 3));
        cx.simulate_keystrokes("x");
        assert_cursors(&mut cx, &view.input, "ax|b\nax|b\nax|b");
    }

    #[gpui::test]
    fn test_multi_cursor_platform_word_selection_dispatch(cx: &mut TestAppContext) {
        let view = InputView::<EditorMode>::new(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        setup_cursors(&mut cx, &view.input, "one |two\none |two");
        cx.update(|window, cx| {
            view.input.update(cx, |state, cx| state.focus(window, cx));
        });
        #[cfg(any(target_os = "macos", target_os = "linux"))]
        cx.simulate_keystrokes("alt-shift-right");
        #[cfg(not(any(target_os = "macos", target_os = "linux")))]
        cx.simulate_keystrokes("ctrl-shift-right");
        cx.simulate_keystrokes("x");
        assert_cursors(&mut cx, &view.input, "one x|\none x|");
        setup_cursors(&mut cx, &view.input, "one two|\none two|");
        #[cfg(any(target_os = "macos", target_os = "linux"))]
        cx.simulate_keystrokes("alt-shift-left");
        #[cfg(not(any(target_os = "macos", target_os = "linux")))]
        cx.simulate_keystrokes("ctrl-shift-left");
        cx.simulate_keystrokes("x");
        assert_cursors(&mut cx, &view.input, "one x|\none x|");
    }

    #[cfg(not(target_os = "macos"))]
    #[gpui::test]
    fn test_multi_cursor_horizontal_selection_dispatch(cx: &mut TestAppContext) {
        let view = InputView::<EditorMode>::new(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        setup_cursors(&mut cx, &view.input, "ab\na|b");
        cx.update(|window, cx| {
            view.input.update(cx, |state, cx| state.focus(window, cx));
        });
        #[cfg(target_os = "windows")]
        cx.simulate_keystrokes("ctrl-alt-up");
        #[cfg(not(target_os = "windows"))]
        cx.simulate_keystrokes("alt-shift-up");
        #[cfg(target_os = "linux")]
        cx.simulate_keystrokes("shift-right");
        #[cfg(not(target_os = "linux"))]
        cx.simulate_keystrokes("alt-shift-right");
        view.input.read_with(&cx, |state, _| {
            assert_eq!(
                state
                    .selections
                    .iter()
                    .map(|s| s.start..s.end)
                    .collect::<Vec<_>>(),
                vec![4..5, 1..2]
            );
        });
        #[cfg(target_os = "linux")]
        cx.simulate_keystrokes("shift-left shift-left");
        #[cfg(not(target_os = "linux"))]
        cx.simulate_keystrokes("alt-shift-left alt-shift-left");
        view.input.read_with(&cx, |state, _| {
            assert_eq!(
                state
                    .selections
                    .iter()
                    .map(|s| s.start..s.end)
                    .collect::<Vec<_>>(),
                vec![3..4, 0..1]
            );
        });
        cx.simulate_keystrokes("x");
        assert_cursors(&mut cx, &view.input, "x|b\nx|b");
    }

    #[gpui::test]
    fn test_multi_cursor_alt_click_dispatch(cx: &mut TestAppContext) {
        cx.update(crate::init);
        let view = InputView::<EditorMode>::new(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        setup_cursors(&mut cx, &view.input, "a|b\nab\nab");
        cx.update(|window, cx| {
            view.input.update(cx, |state, cx| state.focus(window, cx));
        });
        let position = view.input.read_with(&cx, |state, _| {
            let bounds = state.last_bounds.unwrap();
            let layout = state.last_layout.as_ref().unwrap();
            bounds.origin + point(layout.line_number_width + px(2.), layout.line_height * 1.5)
        });
        // Junction: IntelliJ adds a caret with Alt+Shift+click; Alt+click
        // alone only places the caret (the start of an Alt+drag block).
        cx.simulate_click(
            position,
            gpui::Modifiers {
                alt: true,
                shift: true,
                ..Default::default()
            },
        );
        view.input
            .read_with(&cx, |state, _| assert_eq!(state.selections.len(), 2));
    }

    #[gpui::test]
    fn test_word_delete_undo_restores_caret(cx: &mut TestAppContext) {
        let view = multi_line(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        setup_cursors(&mut cx, &view.input, "hello|");
        cx.update(|window, cx| {
            view.input.update(cx, |state, cx| {
                state.delete_previous_word(&DeleteToPreviousWordStart, window, cx);
                state.undo(&Undo, window, cx);
                assert_eq!(state.selected_range(), 5..5);
            });
        });
    }

    #[gpui::test]
    fn test_word_deletes_stop_at_lines_and_blanks(cx: &mut TestAppContext) {
        // IntelliJ's DeleteToWordBoundaryHandler (EditorDeleteToWord*.txt).
        let view = multi_line(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        let cases = [
            // Delete to Word End.
            (true, "s|ome text", "s| text"),
            (true, "text|\nother", "text|other"),
            (true, "foo|   bar", "foo|bar"),
            (true, "x  \n|  b", "x  \n|b"),
            (true, "foo|   \nbar", "foo|\nbar"),
            (true, "a|, b", "a| b"),
            (true, "ab|\r\ncd", "ab|cd"),
            (false, "ab\r\n|cd", "ab|cd"),
            // Delete to Word Start.
            (false, "some t|ext", "some |ext"),
            (false, "text\n|other", "text|other"),
            (false, "x\n  |b", "x\n|b"),
            (false, "x  \n|  b", "x  |  b"),
            (false, "foo   |bar", "|bar"),
        ];
        for (forward, before, after) in cases {
            setup_cursors(&mut cx, &view.input, before);
            cx.update(|window, cx| {
                view.input.update(cx, |state, cx| {
                    if forward {
                        state.delete_next_word(&DeleteToNextWordEnd, window, cx);
                    } else {
                        state.delete_previous_word(&DeleteToPreviousWordStart, window, cx);
                    }
                });
            });
            assert_cursors(&mut cx, &view.input, after);
        }
    }

    #[gpui::test]
    fn test_merged_delete_undo_restores_all_carets(cx: &mut TestAppContext) {
        let view = multi_line(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        setup_cursors(&mut cx, &view.input, "a|b|c");
        cx.update(|window, cx| {
            view.input.update(cx, |state, cx| {
                state.backspace(&Backspace, window, cx);
                state.undo(&Undo, window, cx);
            });
        });
        assert_cursors(&mut cx, &view.input, "a|b|c");
    }

    #[gpui::test]
    fn test_shift_end_respects_soft_wrap_end(cx: &mut TestAppContext) {
        let view = InputView::<EditorMode>::new(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        cx.update(|window, cx| {
            view.input.update(cx, |state, cx| {
                state.set_value("abcdef ".repeat(30), window, cx);
                state.display_map.on_layout_changed(Some(px(60.)), cx);
                let line = state.display_map.line(0).unwrap();
                assert!(line.wrapped_lines.len() > 1);
                let boundary = line.wrapped_lines[0].end;
                state.move_to_with_affinity(boundary, None, true, cx);
                state.select_to_end_of_line(&SelectToEndOfLine, window, cx);
                // Junction: End stops before the trailing whitespace first, as
                // IntelliJ's `EditorActionUtil.moveCaretToLineEnd`.
                assert_eq!(state.selected_range(), boundary..state.text.len() - 1);
            });
        });
    }

    #[gpui::test]
    fn test_outdent_unindented_unicode_is_unchanged(cx: &mut TestAppContext) {
        let view = multi_line(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        setup_cursors(&mut cx, &view.input, "|你好\n|世界");
        cx.update(|window, cx| {
            view.input.update(cx, |state, cx| {
                state.outdent(false, window, cx);
                state.outdent(true, window, cx);
            });
        });
        assert_cursors(&mut cx, &view.input, "|你好\n|世界");
    }

    #[gpui::test]
    fn test_column_selection_stays_on_unicode_boundaries(cx: &mut TestAppContext) {
        let view = multi_line(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        setup_cursors(&mut cx, &view.input, "ab\n你好\ncd");
        cx.update(|window, cx| {
            view.input.update(cx, |state, cx| {
                state.build_columnar_selection(
                    ColumnarPoint::new(1, 0),
                    ColumnarPoint::new(11, 0),
                    cx,
                );
                let text = state.value();
                for sel in state.selections.iter() {
                    assert!(text.is_char_boundary(sel.start));
                    assert!(text.is_char_boundary(sel.end));
                }
                state.replace_text_in_range(None, "X", window, cx);
            });
        });
    }

    #[gpui::test]
    fn test_editor_decorations_follow_typing(cx: &mut TestAppContext) {
        let view = InputView::<EditorMode>::new(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        cx.update(|window, cx| {
            view.input.update(cx, |state, cx| {
                state.set_value("abc def", window, cx);
                state.create_decorations_collection(
                    vec![crate::input::TextDecoration::new(
                        4..7,
                        gpui::HighlightStyle::default(),
                    )],
                    cx,
                );
                state.set_selected_range(0..0, cx);
                state.replace_text_in_range(None, "X", window, cx);
                let layers = state.extras.decoration_layers();
                assert_eq!(layers.into_iter().flatten().next().unwrap().range, 5..8);
            });
        });
    }

    #[gpui::test]
    fn test_backspace_preserves_escaped_quote_terminator(cx: &mut TestAppContext) {
        let view = InputView::<EditorMode>::new(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        setup_cursors(&mut cx, &view.input, r#"{"s":"\"|"}"#);
        cx.update(|window, cx| {
            view.input.update(cx, |state, cx| {
                set_test_syntax_provider(std::rc::Rc::new(StringAllProvider), cx);
                state.backspace(&Backspace, window, cx);
            });
        });
        assert_cursors(&mut cx, &view.input, r#"{"s":"\|"}"#);
    }

    #[gpui::test]
    fn test_ordinary_typing_does_not_query_syntax(cx: &mut TestAppContext) {
        struct UnexpectedQuery;
        impl crate::input::SyntaxContextProvider for UnexpectedQuery {
            fn context_at(&self, _: &ropey::Rope, _: usize) -> crate::input::SyntaxContext {
                panic!("ordinary typing must not query syntax");
            }
        }
        let view = InputView::<EditorMode>::new(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        setup_cursors(&mut cx, &view.input, "|");
        cx.update(|window, cx| {
            view.input.update(cx, |state, cx| {
                set_test_syntax_provider(std::rc::Rc::new(UnexpectedQuery), cx);
                for c in ["a", "b", "c"] {
                    state.replace_text_in_range(None, c, window, cx);
                }
            });
        });
        assert_cursors(&mut cx, &view.input, "abc|");
    }

    #[gpui::test]
    fn test_auto_close_is_atomic_at_history_limit(cx: &mut TestAppContext) {
        let view = InputView::<EditorMode>::new(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        setup_cursors(&mut cx, &view.input, "|");
        cx.update(|window, cx| {
            view.input.update(cx, |state, cx| {
                for _ in 0..999 {
                    state.replace_text_in_range(None, "a", window, cx);
                }
                state.replace_text_in_range(None, "(", window, cx);
                state.undo(&Undo, window, cx);
                assert!(!state.text.to_string().contains('('));
                assert!(!state.text.to_string().contains(')'));
                state.redo(&Redo, window, cx);
            });
        });
        assert_cursors(&mut cx, &view.input, &format!("{}(|)", "a".repeat(999)));
    }

    #[gpui::test]
    fn test_comment_closer_is_inserted_literally(cx: &mut TestAppContext) {
        let view = InputView::<EditorMode>::new(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        setup_cursors(&mut cx, &view.input, "// (|)");
        cx.update(|window, cx| {
            view.input.update(cx, |state, cx| {
                set_test_syntax_provider(std::rc::Rc::new(CommentAllProvider), cx);
                state.replace_text_in_range(None, ")", window, cx);
            });
        });
        assert_cursors(&mut cx, &view.input, "// ()|)");
    }

    #[gpui::test]
    fn test_explicit_range_skip_does_not_delete_existing_closer_on_undo(cx: &mut TestAppContext) {
        let view = InputView::<EditorMode>::new(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        setup_cursors(&mut cx, &view.input, "(a|)");
        let before = view.input.read_with(&cx, |state, _| state.text.to_string());
        cx.update(|window, cx| {
            view.input.update(cx, |state, cx| {
                state.replace_text_in_range(Some(2..2), ")", window, cx);
            });
        });
        assert_cursors(&mut cx, &view.input, "(a)|");
        cx.update(|window, cx| {
            view.input
                .update(cx, |state, cx| state.undo(&Undo, window, cx));
        });
        view.input.read_with(&cx, |state, _| {
            assert_eq!(
                state.text.to_string(),
                before,
                "skip must not remove an existing closer on undo"
            );
        });
    }

    #[gpui::test]
    fn test_pair_redo_restores_interior_cursor(cx: &mut TestAppContext) {
        let view = InputView::<EditorMode>::new(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        setup_cursors(&mut cx, &view.input, "|");
        cx.update(|window, cx| {
            view.input.update(cx, |state, cx| {
                state.replace_text_in_range(None, "(", window, cx);
            });
        });
        assert_cursors(&mut cx, &view.input, "(|)");
        cx.update(|window, cx| {
            view.input.update(cx, |state, cx| {
                state.undo(&Undo, window, cx);
                state.redo(&Redo, window, cx);
            });
        });
        assert_cursors(&mut cx, &view.input, "(|)");
    }

    #[gpui::test]
    fn test_pair_enter_redo_restores_interior_cursor(cx: &mut TestAppContext) {
        let view = InputView::<EditorMode>::new(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        setup_cursors(&mut cx, &view.input, "{|}");
        cx.update(|window, cx| {
            view.input.update(cx, |state, cx| {
                state.enter(
                    &Enter {
                        secondary: false,
                        shift: false,
                    },
                    window,
                    cx,
                );
            });
        });
        assert_cursors(&mut cx, &view.input, "{\n  |\n}");
        cx.update(|window, cx| {
            view.input.update(cx, |state, cx| {
                state.undo(&Undo, window, cx);
            });
        });
        assert_cursors(&mut cx, &view.input, "{|}");
        cx.update(|window, cx| {
            view.input
                .update(cx, |state, cx| state.redo(&Redo, window, cx));
        });
        assert_cursors(&mut cx, &view.input, "{\n  |\n}");
    }

    #[gpui::test]
    fn test_auto_close_parens(cx: &mut TestAppContext) {
        let view = InputView::<EditorMode>::new(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        setup_cursors(&mut cx, &view.input, "|");
        cx.update(|window, cx| {
            view.input.update(cx, |state, cx| {
                state.replace_text_in_range(None, "(", window, cx);
            });
        });
        assert_cursors(&mut cx, &view.input, "(|)");
        // Selection must be collapsed: typing next must insert, not replace.
        cx.update(|window, cx| {
            view.input.update(cx, |state, cx| {
                state.replace_text_in_range(None, "x", window, cx);
            });
        });
        assert_cursors(&mut cx, &view.input, "(x|)");
    }

    #[gpui::test]
    fn test_end_on_blank_line(cx: &mut TestAppContext) {
        let view = InputView::<EditorMode>::new(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        let mut press = |on: bool, text: &str, expected: &str| {
            setup_cursors(&mut cx, &view.input, text);
            cx.update(|window, cx| {
                view.input.update(cx, |state, cx| {
                    state.set_tab_size(crate::input::TabSize { tab_size: 2, hard_tabs: false }, cx);
                    state.set_smart_end(on);
                    state.end(&MoveEnd, window, cx);
                });
            });
            assert_cursors(&mut cx, &view.input, expected);
        };
        press(true, "f {\n |\n}", "f {\n  |\n}");
        press(true, "f {\n  x\n|      \n}", "f {\n  x\n  |\n}");
        press(true, "f {\n  g {\n  }\n| \n}", "f {\n  g {\n  }\n  |\n}");
        // Text on the line, or turned off: the usual End.
        press(true, "a|bc\nd", "abc|\nd");
        press(false, "f {\n| \n}", "f {\n |\n}");
    }

    #[gpui::test]
    fn test_unindent_on_backspace(cx: &mut TestAppContext) {
        let view = InputView::<EditorMode>::new(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        let mut press = |mode: SmartBackspace, text: &str, expected: &str| {
            setup_cursors(&mut cx, &view.input, text);
            cx.update(|window, cx| {
                view.input.update(cx, |state, cx| {
                    state.set_tab_size(crate::input::TabSize { tab_size: 2, hard_tabs: false }, cx);
                    state.set_smart_backspace(mode);
                    state.backspace(&Backspace, window, cx);
                });
            });
            assert_cursors(&mut cx, &view.input, expected);
        };
        let proper = SmartBackspace::AutoIndent;
        // At the proper indent: joined to the line above.
        press(proper, "f {\n  |\n}", "f {|\n}");
        press(proper, "f {\n  |x\n}", "f {|x\n}");
        press(proper, "a\n|  b", "a|  b");
        press(proper, "a = 1\n|b", "a = 1|b");
        // Further right: back to the proper indent.
        press(proper, "f {\n      |x\n}", "f {\n  |x\n}");
        press(proper, "f { g()\n      |x\n}", "f { g()\n  |x\n}");
        press(proper, "f {\n    |}", "f {\n|}");
        press(proper, "a\n \n  |b", "a\n \n|b");
        // A call chain's line belongs a continuation indent in.
        press(proper, "a\n  b\n    |.c()", "a\n  b|.c()");
        press(proper, "a\n  b\n      |.c()", "a\n  b\n    |.c()");
        // A blank line above goes.
        press(proper, "f {\n \n  |x\n}", "f {\n  |x\n}");
        // Text before the caret: one character.
        press(proper, "f {\n  x |\n}", "f {\n  x|\n}");
        // To nearest indent position.
        press(SmartBackspace::Indent, "    |x", "  |x");
        press(SmartBackspace::Indent, "   |x", "  |x");
        press(SmartBackspace::Off, "    |x", "   |x");
    }

    #[gpui::test]
    fn test_insert_pair_brace_on_enter(cx: &mut TestAppContext) {
        let view = InputView::<EditorMode>::new(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        let mut press = |on: bool, text: &str, expected: &str| {
            setup_cursors(&mut cx, &view.input, text);
            cx.update(|window, cx| {
                view.input.update(cx, |state, cx| {
                    state.set_tab_size(crate::input::TabSize { tab_size: 2, hard_tabs: false }, cx);
                    state.set_insert_pair_brace(on);
                    state.enter(&Enter { secondary: false, shift: false }, window, cx);
                });
            });
            assert_cursors(&mut cx, &view.input, expected);
        };
        press(true, "f {|", "f {\n  |\n}");
        press(true, "f {|  ", "f {\n  |\n}");
        // The rest of the line moves into the block.
        press(true, "f {|x()", "f {\n  |x()\n}");
        press(true, "  g {| x()\n  y", "  g {\n    |x()\n  }\n  y");
        // With the lines of a bracket opened on it.
        press(true, "f {|a(1,\n  2)\nb", "f {\n  |a(1,\n    2)\n}\nb");
        // Before a closer or separator.
        press(true, "f({|)", "f({\n  |\n})");
        press(true, "{{|", "{{\n  |\n}}");
        // A `}` later closes it: Enter as usual.
        press(true, "f {|\n  x\n}", "f {\n  |\n  x\n}");
        press(true, "a {\n  f {|\n}", "a {\n  f {\n    |\n  }\n}");
        // Not right after the `{`, or turned off.
        press(true, "f { |", "f { \n  |");
        press(false, "f {|", "f {\n  |");
    }

    /// C-style comments and strings, found by scanning the text.
    struct CStyleComments;
    impl crate::input::SyntaxContextProvider for CStyleComments {
        fn context_at(&self, text: &ropey::Rope, offset: usize) -> crate::input::SyntaxContext {
            use crate::input::SyntaxContext;
            let s = text.to_string();
            let b = s.as_bytes();
            let mut i = 0;
            while i < b.len() {
                let (end, context) = if b[i..].starts_with(b"//") {
                    (s[i..].find('\n').map_or(s.len(), |n| i + n) + 1, SyntaxContext::Comment)
                } else if b[i..].starts_with(b"/*") {
                    (s[i + 2..].find("*/").map_or(s.len() + 1, |n| i + 2 + n + 2), SyntaxContext::Comment)
                } else if b[i] == b'"' {
                    (s[i + 1..].find('"').map_or(s.len() + 1, |n| i + 1 + n + 1), SyntaxContext::String)
                } else {
                    i += 1;
                    continue;
                };
                // Like the tree-sitter provider, a caret before a comment or
                // a string is outside it.
                let start = i + 1;
                if offset >= start && offset < end {
                    return context;
                }
                i = end;
            }
            SyntaxContext::Code
        }
    }

    #[gpui::test]
    fn test_kdoc_link_bracket(cx: &mut TestAppContext) {
        let typed = |cx: &mut TestAppContext, language: &'static str, text: &str, typed: &str, expected: &str| {
            let view = InputView::<EditorMode>::build_with(cx, move |window, cx| {
                crate::input::EditorState::new(window, cx).language(language)
            });
            let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
            setup_cursors(&mut cx, &view.input, text);
            cx.update(|window, cx| {
                set_test_syntax_provider(Rc::new(CStyleComments), cx);
                view.input.update(cx, |state, cx| {
                    for c in typed.chars() {
                        state.replace_text_in_range(None, &c.to_string(), window, cx);
                    }
                });
            });
            assert_cursors(&mut cx, &view.input, expected);
        };
        // `KDocTypedHandlerTest`.
        typed(cx, "kotlin", "/** | */", "[", "/** [|] */");
        typed(cx, "kotlin", "/** a. */\n/**\n * |a\n */", "[", "/** a. */\n/**\n * [|]a\n */");
        typed(cx, "kotlin", "/** | */", "[]", "/** []| */");
        typed(cx, "kotlin", "/** | */", "[a]", "/** [a]| */");
        // An alias types as its language does.
        typed(cx, "kt", "/** | */", "[", "/** [|] */");
        typed(cx, "kts", "val a = \"$|\"", "{", "val a = \"${|}\"");
        typed(cx, "kts", "fun |", "<", "fun <|>");
        // Not in other comments, nor in Java's.
        typed(cx, "kotlin", "/** a */\n// |", "[", "/** a */\n// [|");
        typed(cx, "kotlin", "/* | */", "[", "/* [| */");
        typed(cx, "java", "/** | */", "[", "/** [| */");
    }

    #[gpui::test]
    fn test_enter_in_comments(cx: &mut TestAppContext) {
        let press = |cx: &mut TestAppContext, language: &'static str, text: &str, expected: &str| {
            let view = InputView::<EditorMode>::build_with(cx, move |window, cx| {
                crate::input::EditorState::new(window, cx).language(language)
            });
            let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
            setup_cursors(&mut cx, &view.input, text);
            cx.update(|window, cx| {
                set_test_syntax_provider(Rc::new(CStyleComments), cx);
                view.input.update(cx, |state, cx| {
                    state.enter(&Enter { secondary: false, shift: false }, window, cx);
                });
            });
            assert_cursors(&mut cx, &view.input, expected);
        };
        // Line comments (IntelliJ's enterAction/lineComment and the Kotlin
        // commenter cases).
        press(cx, "kotlin", "// com|ment\nfun test() = 0", "// com\n// |ment\nfun test() = 0");
        press(cx, "java", "    // abc| def", "    // abc\n    // |def");
        press(cx, "java", "    // abc| //def", "    // abc \n    // |def");
        press(cx, "java", "    // abc| // def", "    // abc \n    // |def");
        press(cx, "java", "//   wide| text", "//   wide\n//   |text");
        press(cx, "java", "// TODO fix| this", "// TODO fix\n//  |this");
        press(cx, "java", "f(); // a| b", "f(); // a\n|// b");
        // At the comment's end: Enter as usual.
        press(cx, "java", "// abc|\nx", "// abc\n|\nx");
        press(cx, "java", "// abc| \nx", "// abc\n|\nx");
        // Doc and block comments.
        press(cx, "kotlin", "/**\n * x|\n */", "/**\n * x\n * |\n */");
        press(cx, "kotlin", "/**\n * fo|o\n */", "/**\n * fo\n * |o\n */");
        press(cx, "kotlin", "/**\n * @param foo|\n */", "/**\n * @param foo\n * |\n */");
        press(
            cx,
            "java",
            "  /** @return may return |{@code null}*/",
            "  /** @return may return \n   * |{@code null}*/",
        );
        press(cx, "kotlin", "/*\n   x|\n */", "/*\n   x\n   |\n */");
        press(cx, "kotlin", "/*\n       fo|o\n */", "/*\n       fo\n       |o\n */");
        press(cx, "java", "    /* a\n    b|\n    */", "    /* a\n    b\n    |\n    */");
        // A `/**` or `/*` that nothing closes gets its end.
        press(cx, "kotlin", "/**|\nfun test() = 0", "/**\n * |\n */\nfun test() = 0");
        press(cx, "kotlin", "/*|\nfun test() = 0", "/*\n|\n */\nfun test() = 0");
        press(cx, "java", "class Test {\n  /*|\n}", "class Test {\n  /*\n   * |\n   */\n}");
        press(cx, "java", "/**|\n * x\n */", "/**\n * |\n * x\n */");
        press(cx, "java", "/**|void f();\n", "/**\n * |\n */\nvoid f();\n");
        // Javadoc stubs (enterAction/javaDoc), the `/**` taking the indent
        // of what it documents.
        press(
            cx,
            "java",
            "class Test {\n/**|\n    public void foo(int param);\n}",
            "class Test {\n    /**\n     * |\n     * @param param\n     */\n    public void foo(int param);\n}",
        );
        press(
            cx,
            "java",
            "class Test {\n/**|public void foo(int param);\n}",
            "class Test {\n/**\n * |\n * @param param\n */\npublic void foo(int param);\n}",
        );
        press(cx, "java", "/**|\nclass Test<T> {}", "/**\n * |\n * @param <T>\n */\nclass Test<T> {}");
        press(
            cx,
            "java",
            "class Test {\n  /**|\n  <T> void foo (T t){}\n}",
            "class Test {\n  /**\n   * |\n   * @param t\n   * @param <T>\n   */\n  <T> void foo (T t){}\n}",
        );
        press(
            cx,
            "java",
            "/**   |\nint f(String s) throws IOException {",
            "/**\n * |\n * @param s\n * @return\n * @throws IOException\n */\nint f(String s) throws IOException {",
        );
        // None in Kotlin, nor for a comment that closes on its line.
        press(cx, "kotlin", "/**|\nfun f(a: Int) = 0", "/**\n * |\n */\nfun f(a: Int) = 0");
        press(cx, "java", "/** |Doc */\nvoid f();", "/** \n * |Doc */\nvoid f();");
        // A KDoc on one line (SingleLineKDoc*).
        press(cx, "kotlin", "/** |Test comment */\nfun testFun() {}", "/**\n * |Test comment\n */\nfun testFun() {}");
        press(
            cx,
            "kotlin",
            "class Test {\n    /** |Test comment */\n    fun testFun() {}\n}",
            "class Test {\n    /**\n     * |Test comment\n     */\n    fun testFun() {}\n}",
        );
        press(cx, "kotlin", "class Foo { /** |Doc */ fun foo() {} }", "class Foo { /**\n * |Doc\n */ fun foo() {} }");
        press(cx, "kotlin", "class Foo { /**|Doc*/ fun foo() {} }", "class Foo { /**\n * |Doc\n */ fun foo() {} }");
        press(cx, "kotlin", "/** |Test comment*/\nfun testFun() {}", "/**\n * |Test comment\n */\nfun testFun() {}");
        press(cx, "kotlin", "/** Test| comment */", "/** Test\n * |comment\n */");
        press(cx, "kotlin", "/** A */ fun a() {}|/** B */ fun b() {}", "/** A */ fun a() {}\n|/** B */ fun b() {}");
        // Not in a comment, or another language.
        press(cx, "java", "s = \"// a|b\";", "s = \"// a\" +\n  \"|b\";");
        press(cx, "sql", "-- a /* b|c", "-- a /* b\n|c");
    }

    #[test]
    fn test_string_split_at() {
        let split = |line: &str, kotlin: bool| {
            let at = line.find('|').unwrap();
            super::string_split_at(&line.replace('|', ""), at, kotlin)
        };
        assert_eq!(split("val s = \"foo|bar\"", true), Some((8, 16, 12)));
        assert_eq!(split("val s = \"|\"", true), Some((8, 10, 9)));
        assert_eq!(split("s = \"a\\|nb\";", false), Some((4, 10, 8)));
        assert_eq!(split("s = \"a\\u12|34b\";", false), Some((4, 14, 12)));
        // Not in a string's text.
        assert_eq!(split("val s = |\"foo\"", true), None);
        assert_eq!(split("val s = \"foo\"|", true), None);
        assert_eq!(split("val s = \"\"\"a|b\"\"\"", true), None);
        assert_eq!(split("val c = 'a|'", true), None);
        assert_eq!(split("f() // \"a|b\"", true), None);
        assert_eq!(split("val s = \"a${f(\"x\", y|)}b\"", true), None);
        assert_eq!(split("val s = \"a$na|me b\"", true), None);
        assert_eq!(split("val s = \"unclosed|", true), None);
        // After a template, and in a string inside one.
        assert_eq!(split("val s = \"a${x}|b\"", true), Some((8, 16, 14)));
        assert_eq!(split("val s = \"$name|.b\"", true), Some((8, 17, 14)));
        assert_eq!(split("val s = \"a${f(\"x|y\")}b\"", true), Some((14, 18, 16)));
    }

    #[test]
    fn test_java_doc_stub() {
        let stub = |code: &str| super::java_doc_stub(code);
        assert_eq!(stub("public void foo(int param);"), ["@param param"]);
        assert_eq!(
            stub("@Override\n  public <K, V extends Comparable<V>> Map<K, V> get(@NonNull K key, final V[] values,\n      int... rest) throws IOException, X {"),
            ["@param key", "@param values", "@param rest", "@param <K>", "@param <V>", "@return", "@throws IOException", "@throws X"]
        );
        assert_eq!(stub("public Test(int a) {"), ["@param a"]);
        assert_eq!(stub("void run() {"), Vec::<String>::new());
        assert_eq!(stub("record Point(int x, @Nullable Integer y) {}"), ["@param x", "@param y"]);
        assert_eq!(stub("public class Test<T extends Number, U> {"), ["@param <T>", "@param <U>"]);
        assert_eq!(stub("private int count = 0;"), Vec::<String>::new());
        assert_eq!(stub("void record() {"), Vec::<String>::new());
        assert_eq!(stub("@interface Foo {"), Vec::<String>::new());
        assert_eq!(stub("String[] names() {"), ["@return"]);
    }

    #[gpui::test]
    fn test_enter_after_kotlin_enter_handler_cases(cx: &mut TestAppContext) {
        let press = |cx: &mut TestAppContext, language: &'static str, text: &str, expected: &str| {
            let view = InputView::<EditorMode>::build_with(cx, move |window, cx| {
                crate::input::EditorState::new(window, cx).language(language)
            });
            let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
            setup_cursors(&mut cx, &view.input, text);
            cx.update(|window, cx| {
                set_test_syntax_provider(Rc::new(CStyleComments), cx);
                view.input.update(cx, |state, cx| {
                    state.set_tab_size(crate::input::TabSize { tab_size: 4, hard_tabs: false }, cx);
                    state.enter(&Enter { secondary: false, shift: false }, window, cx);
                });
            });
            assert_cursors(&mut cx, &view.input, expected);
        };
        // The spaces after the caret don't go down (ElseWithBrace, Try2).
        press(cx, "kotlin", "fun f() {\n    if (a) b\n    else| {\n    }\n}", "fun f() {\n    if (a) b\n    else\n    |{\n    }\n}");
        press(cx, "kotlin", "val a = try| /* x */ {\n}", "val a = try\n|/* x */ {\n}");
        press(cx, "java", "f(a,| b);", "f(a,\n|b);");
        // But do in strings and comments.
        press(cx, "kotlin", "val s = \"\"\"a| b\"\"\"", "val s = \"\"\"a\n| b\"\"\"");
        // A lambda's braces with spaces or an arrow between (InLambdaAfterArrow*).
        press(cx, "kotlin", "val a: (String) -> String = { some ->|}", "val a: (String) -> String = { some ->\n    |\n}");
        press(cx, "kotlin", "val a: (String) -> String = { some -> |}", "val a: (String) -> String = { some ->\n    |\n}");
        press(cx, "kotlin", "    x.foo { | }", "    x.foo {\n        |\n    }");
        press(cx, "kotlin", "fun f() { |}", "fun f() {\n    |\n}");
        // Not a Kotlin lambda, or something else before the `}`.
        press(cx, "kotlin", "val a = { x -> 1 |}", "val a = { x -> 1 \n|}");
    }

    #[gpui::test]
    fn test_enter_on_a_blank_line_indents_where_the_line_belongs(cx: &mut TestAppContext) {
        let press = |cx: &mut TestAppContext, text: &str, expected: &str| {
            let view = InputView::<EditorMode>::build_with(cx, move |window, cx| {
                crate::input::EditorState::new(window, cx).language("kotlin")
            });
            let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
            setup_cursors(&mut cx, &view.input, text);
            cx.update(|window, cx| {
                set_test_syntax_provider(Rc::new(CStyleComments), cx);
                view.input.update(cx, |state, cx| {
                    state.set_tab_size(crate::input::TabSize { tab_size: 4, hard_tabs: false }, cx);
                    state.enter(&Enter { secondary: false, shift: false }, window, cx);
                });
            });
            // `parse_cursor_spec` drops empty lines, which this is about.
            let at = expected.find('|').unwrap();
            let expected_text = format!("{}{}\n", &expected[..at], &expected[at + 1..]);
            view.input.read_with(&cx, |state, _| {
                assert_eq!(state.text.to_string(), expected_text);
                assert_eq!(state.cursor(), at);
            });
        };
        // Between two members: the members' indent, not the blank line's.
        press(cx, "class A {\n    val a = 1\n|\n    val b = 2\n}", "class A {\n    val a = 1\n\n    |\n    val b = 2\n}");
        // After a block's `{`, and after a nested block's `}`.
        press(cx, "class A {\n|\n    val b = 2\n}", "class A {\n\n    |\n    val b = 2\n}");
        press(cx, "class A {\n    fun f() {\n    }\n|\n}", "class A {\n    fun f() {\n    }\n\n    |\n}");
        // A blank line holding spaces, the caret among them.
        press(cx, "class A {\n    val a = 1\n  |\n}", "class A {\n    val a = 1\n  \n    |\n}");
        // At the top level: none.
        press(cx, "fun f() {\n}\n|", "fun f() {\n}\n\n|");
    }

    #[gpui::test]
    fn test_backspace_after_kotlin_backspace_handler_cases(cx: &mut TestAppContext) {
        let press = |cx: &mut TestAppContext, language: &'static str, text: &str, expected: &str| {
            let view = InputView::<EditorMode>::build_with(cx, move |window, cx| {
                crate::input::EditorState::new(window, cx).language(language)
            });
            let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
            setup_cursors(&mut cx, &view.input, text);
            cx.update(|window, cx| {
                set_test_syntax_provider(Rc::new(CStyleComments), cx);
                view.input.update(cx, |state, cx| state.backspace(&Backspace, window, cx));
            });
            assert_cursors(&mut cx, &view.input, expected);
        };
        let f = "fun foo(f: () -> Unit) = Unit\n\nfun bar() {\n";
        let kt = |body: &str| format!("{f}{body}\n}}\n");
        // An empty lambda goes as a whole (lambdaInline, lambdaMultiline,
        // lambdaNestedEmpty, lambdaAsExplicitArgument).
        press(cx, "kotlin", &kt("    foo{|}"), &kt("    foo|"));
        press(cx, "kotlin", &kt("    foo {|\n    }"), &kt("    foo|"));
        press(cx, "kotlin", &kt("    foo { foo {| } }"), &kt("    foo { foo| }"));
        press(cx, "kotlin", &kt("    foo({| })"), &kt("    foo(|)"));
        press(cx, "kotlin", &kt("    foo {| }\n    foo {}"), &kt("    foo|\n    foo {}"));
        // With a body, or when the braces don't balance, only the spaces
        // before `{` go with it (lambdaWithCode, lambdaInsideUnclosedBlock).
        press(cx, "kotlin", &kt("    foo{| println(\"Hello\")}"), &kt("    foo| println(\"Hello\")}"));
        press(cx, "kotlin", "fun bar() {\n    if (true) {\n    foo {| }\n}\n", "fun bar() {\n    if (true) {\n    foo| }\n}\n");
        press(cx, "kotlin", &format!("{f}    foo {{|\n}}"), &format!("{f}    foo|\n}}"));
        // At the end of the file, or not a lambda: one character.
        press(cx, "kotlin", "fun bar() {\n    foo {|\n", "fun bar() {\n    foo |\n");
        press(cx, "kotlin", "fun bar() {\n    if (a) {| }\n}", "fun bar() {\n    if (a) | }\n}");
        press(cx, "kotlin", "class A {| }", "class A | }");
        press(cx, "kotlin", &kt("    foo{ |}"), &kt("    foo{|}"));
        // A string template's braces (stringTemplateBrackets, escapedStringTemplate).
        press(cx, "kotlin", "val s = \"${|}\"", "val s = \"$|\"");
        press(cx, "kotlin", "val s = \"\\${|}\"", "val s = \"\\$|}\"");
        // Raw string quotes (rawStringDelete, rawStringInOpenQuote).
        press(cx, "kotlin", "val test = \"\"\"|\"\"\"", "val test = |");
        press(cx, "kotlin", "val test = \"\"|\"\"\"\"", "val test = \"|\"\"\"\"");
        // Type arguments (typeArguments), also in Java.
        press(cx, "kotlin", "val f = ContainerUtil.newArrayList<|>()", "val f = ContainerUtil.newArrayList|()");
        press(cx, "kotlin", "fun <|>", "fun |");
        press(cx, "java", "List<|> a;", "List| a;");
        press(cx, "kotlin", "if (a <|> b)", "if (a |> b)");
    }

    #[test]
    fn test_c_comment_stripping() {
        assert_eq!(strip_c_comments("a // x\nb /* y\n z */ c /* open"), "a  \nb   c  ");
        assert_eq!(strip_c_comments("a / b /*/ c */ d //"), "a / b   d  ");
        assert_eq!(strip_c_comments("x = 1;/"), "x = 1;/");
        assert_eq!(skip_c_comments("  // a\n /* b */\n  case 1"), "case 1");
        assert_eq!(skip_c_comments(" /* open"), "");
        // Linear in the number of comments: 20 000 line comments.
        let many = "x; // c\n".repeat(20_000);
        let start = std::time::Instant::now();
        assert_eq!(strip_c_comments(&many).len(), "x;  \n".len() * 20_000);
        assert!(start.elapsed() < std::time::Duration::from_secs(1));
    }

    #[gpui::test]
    fn test_kotlin_lambda_brace_detection(_cx: &mut TestAppContext) {
        for line in ["    foo ", "    foo(1) ", "val a = ", "    foo(", "    a.b<Int>", "    x -> bar ", "    foo { foo "] {
            assert!(kotlin_brace_opens_lambda(line), "{line:?}");
        }
        for line in [
            "    if (a) ",
            "    } else ",
            "class A ",
            "fun f(): Unit ",
            "fun f(a: Int = 1) ",
            "class A<T> ",
            "    1 -> ",
            "val x = object : Runnable ",
            "    try ",
            "    companion object ",
            "",
        ] {
            assert!(!kotlin_brace_opens_lambda(line), "{line:?}");
        }
        assert!(kotlin_braces_balanced("fun f() {\n  val s = \"}${a.let { it }}\"\n  // }\n  /* } /* } */ */ val c = '}'\n}"));
        assert!(kotlin_braces_balanced("val s = \"\"\"{${x}\"\"\""));
        assert!(!kotlin_braces_balanced("fun f() {\n  if (a) {\n}"));
        assert!(!kotlin_braces_balanced("}{"));
    }

    #[gpui::test]
    fn test_typing_after_kotlin_typed_handler_cases(cx: &mut TestAppContext) {
        let typing = |cx: &mut TestAppContext, language: &'static str, text: &str, typed: &str, expected: &str| {
            let view = InputView::<EditorMode>::build_with(cx, move |window, cx| {
                crate::input::EditorState::new(window, cx).language(language)
            });
            let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
            setup_cursors(&mut cx, &view.input, text);
            cx.update(|window, cx| {
                set_test_syntax_provider(Rc::new(CStyleComments), cx);
                view.input.update(cx, |state, cx| {
                    state.set_tab_size(crate::input::TabSize { tab_size: 4, hard_tabs: false }, cx);
                    for ch in typed.chars() {
                        state.replace_text_in_range(None, &ch.to_string(), window, cx);
                    }
                });
            });
            assert_cursors(&mut cx, &view.input, expected);
        };
        // `<` after a class-like name or `fun` (testTypeLt*), and `>` steps
        // over the generated one (testMoveThroughGT).
        typing(cx, "kotlin", "fun some(a : HashSet|)", "<", "fun some(a : HashSet<|>)");
        typing(cx, "kotlin", "fun |", "<", "fun <|>");
        typing(cx, "kotlin", "class Some| {}", "<T>", "class Some<T>| {}");
        typing(cx, "kotlin", "val a: List<Set<Int|>>", ">>", "val a: List<Set<Int>>|");
        typing(cx, "kotlin", "fun some() { val a = 12; a |}", "<", "fun some() { val a = 12; a <|}");
        typing(cx, "kotlin", "val b = listOf|", "<", "val b = listOf<|");
        typing(cx, "java", "List|", "<", "List<|>");
        typing(cx, "java", "Collections.|", "<", "Collections.<|>");
        // A raw string (testAutoCloseRawString*, testNoAutoCloseRawStringInEnd).
        typing(cx, "kotlin", "val x = \"\"|\nval y = 12", "\"", "val x = \"\"\"|\"\"\"\nval y = 12");
        typing(cx, "kotlin", "val x = \"\"\"|", "\"", "val x = \"\"\"\"|");
        // No `}` for a brace wrapping the body that follows
        // (testDoNotAutoCloseBraceInUnfinished*).
        typing(cx, "kotlin", "fun foo() {\n    if(true) |\n    foo()\n}", "{", "fun foo() {\n    if(true) {|\n    foo()\n}");
        typing(cx, "kotlin", "fun foo() {\n    try\n        |\n    foo()\n}", "{", "fun foo() {\n    try\n    {|\n    foo()\n}");
        typing(cx, "kotlin", "fun foo() {\n    if (a) |\n}", "{", "fun foo() {\n    if (a) {|}\n}");
        typing(cx, "kotlin", "fun foo() {\n    for (e in some.filter |) {\n    }\n}", "{", "fun foo() {\n    for (e in some.filter {|}) {\n    }\n}");
        // Lines moving where they belong (testAutoIndent*, testColonOfSuperTypeList*,
        // testChainCallContinueWithDotWithOfficialCodeStyle, testContinueWith*).
        typing(cx, "kotlin", "fun test() {\n|\n}", "{", "fun test() {\n    {|}\n}");
        typing(cx, "java", "void f() {\n    if (a) {\n        b();\n        |\n}", "}", "void f() {\n    if (a) {\n        b();\n    }|\n}");
        typing(cx, "kotlin", "fun f() {\n    if (ok) {\n    foo()\n    |\n}", "}", "fun f() {\n    if (ok) {\n    foo()\n    }|\n}");
        typing(cx, "kotlin", "fun f() {\n    val s = \"{\"\n        |\n", "}", "fun f() {\n    val s = \"{\"\n}|\n");
        typing(cx, "kotlin", "fun some() {\n    Test()\n    |\n}", ".", "fun some() {\n    Test()\n        .|\n}");
        typing(cx, "kotlin", "fun some() {\n    test()\n    |\n}", "?:", "fun some() {\n    test()\n        ?:|\n}");
        typing(cx, "kotlin", "open class A\nclass B\n|", ":", "open class A\nclass B\n    :|");
        typing(cx, "kotlin", "val i: Int\nprivate get|", "(", "val i: Int\n    private get(|)");
        typing(cx, "kotlin", "var i: Int\n    get() = 42\nset|", "(", "var i: Int\n    get() = 42\n    set(|)");
        // Not at the start of a line, or not after a header.
        typing(cx, "kotlin", "fun some() {\n    a|\n}", ".", "fun some() {\n    a.|\n}");
        typing(cx, "kotlin", "fun f() {\n    val x = 1\n    |\n}", ":", "fun f() {\n    val x = 1\n    :|\n}");
    }

    #[gpui::test]
    fn test_kotlin_data_class_parameter_gets_val(cx: &mut TestAppContext) {
        // testValInserter* in IntelliJ's Kotlin TypedHandlerTest.
        let at = |s: &str| kotlin_val_insert_offset(s);
        assert_eq!(at("data class xxx(x: Int"), Some(15));
        assert_eq!(at("data class xxx(val a: A, b: A"), Some(25));
        assert_eq!(at("data class xxx(\n  val a: A,\n  b: B"), Some(30));
        assert_eq!(at("@JvmInline\nvalue class V<T> private constructor(@Ann(1) private x: List<T> = listOf()"), Some(64));
        assert_eq!(at("data class xxx(x: Int /*comment*/ "), Some(15));
        assert_eq!(at("data class xxx(f: (Int) -> Unit"), Some(15));
        for no in [
            "data class xxx(val x: Int",
            "data class xxx(x: A<B,C",
            "data class xxx(x = 2",
            "data class xxx(x:",
            "data class xxx(x: A>",
            "data class xxx(x",
            "class xxx(x: Int",
            "data class xxx(x: Int) { fun f(a: Int",
            "fun f(a: Int",
        ] {
            assert_eq!(at(no), None, "{no:?}");
        }
        let typing = |cx: &mut TestAppContext, text: &str, typed: &str, expected: &str| {
            let view = InputView::<EditorMode>::build_with(cx, |window, cx| {
                crate::input::EditorState::new(window, cx).language("kotlin")
            });
            let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
            setup_cursors(&mut cx, &view.input, text);
            cx.update(|window, cx| {
                set_test_syntax_provider(Rc::new(CStyleComments), cx);
                view.input.update(cx, |state, cx| state.replace_text_in_range(None, typed, window, cx));
            });
            assert_cursors(&mut cx, &view.input, expected);
        };
        typing(cx, "data class xxx(x: Int|)", ",", "data class xxx(val x: Int,|)");
        typing(cx, "inline class xxx(a: A|)", ")", "inline class xxx(val a: A)|");
        typing(cx, "data class xxx(val a: A, b: A|", ")", "data class xxx(val a: A, val b: A)|");
        typing(cx, "data class xxx(x: Int|)", ".", "data class xxx(x: Int.|)");
    }

    #[gpui::test]
    fn test_typing_braces_after_java_typing_test_cases(cx: &mut TestAppContext) {
        let typing = |cx: &mut TestAppContext, text: &str, typed: &str, expected: &str| {
            let view = InputView::<EditorMode>::build_with(cx, |window, cx| {
                crate::input::EditorState::new(window, cx).language("java")
            });
            let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
            setup_cursors(&mut cx, &view.input, text);
            cx.update(|window, cx| {
                set_test_syntax_provider(Rc::new(CStyleComments), cx);
                view.input.update(cx, |state, cx| {
                    state.set_tab_size(crate::input::TabSize { tab_size: 4, hard_tabs: false }, cx);
                    for ch in typed.chars() {
                        state.replace_text_in_range(None, &ch.to_string(), window, cx);
                    }
                });
            });
            assert_cursors(&mut cx, &view.input, expected);
        };
        let m = |body: &str| format!("class A {{\n    void m() {{\n{body}\n    }}\n}}");
        // In a code block `{` waits for Enter to get its `}`.
        typing(cx, &m("        if (a) |"), "{", &m("        if (a) {|"));
        typing(cx, &m("        if (a) |\n        foo();"), "{", &m("        if (a) {|\n        foo();"));
        typing(cx, &m("        /* class */ try |"), "{", &m("        /* class */ try {|"));
        // But not a lambda, an anonymous or local class, an array initializer
        // (testInsertPairedBraceFor*, testInsertPairedBraceBeforeDot).
        typing(cx, &m("        run(() -> |);"), "{", &m("        run(() -> {|});"));
        typing(cx, &m("        new Runnable() |.run();"), "{", &m("        new Runnable() {|}.run();"));
        typing(cx, &m("        x = foo(new Comparator<String>() |);"), "{", &m("        x = foo(new Comparator<String>() {|});"));
        typing(cx, &m("        class X |"), "{", &m("        class X {|}"));
        typing(cx, &m("        record R(int x) |"), "{", &m("        record R(int x) {|}"));
        typing(cx, &m("        int[] a = |"), "{", &m("        int[] a = {|}"));
        typing(cx, &m("        int[][] a = {|"), "{", &m("        int[][] a = {{|}"));
        // Class bodies and the top level as before.
        typing(cx, "class A |", "{", "class A {|}");
        typing(cx, "class A {\n    void m() |\n}", "{", "class A {\n    void m() {|}\n}");
        // `if (x|)` completes the statement (testFixIfByBrace), unless the
        // condition ends in an anonymous class (testFixIfByBraceNewObject).
        typing(cx, &m("        if (f()|)"), "{", &m("        if (f()) {\n            |\n        }"));
        typing(cx, &m("        while (f()|)"), "{", &m("        while (f()) {\n            |\n        }"));
        typing(cx, &m("        if (f() && new Object()|)"), "{", &m("        if (f() && new Object(){|})"));
        // A switch rule's statements go into the block (testCloseBracesAfterSwitchRule*).
        let sw = |rule: &str| format!("class X {{\n  void m() {{\n    switch (o) {{\n{rule}\n      case 2 -> f();\n    }}\n  }}\n}}");
        typing(cx, &sw("      case 1 -> |\n          a();\n          b();"), "{", &sw("      case 1 -> {|\n          a();\n          b();\n      }"));
        typing(cx, &sw("      case 1 -> | a();"), "{", &sw("      case 1 -> {|\n          a();\n      }"));
        typing(cx, &sw("      case 1 -> |"), "{", &sw("      case 1 -> {|}"));
    }

    #[gpui::test]
    fn test_paren_pairs_before_tokens_like_intellij(cx: &mut TestAppContext) {
        let typing = |cx: &mut TestAppContext, language: &'static str, text: &str, typed: &str, expected: &str| {
            let view = InputView::<EditorMode>::build_with(cx, move |window, cx| {
                crate::input::EditorState::new(window, cx).language(language)
            });
            let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
            setup_cursors(&mut cx, &view.input, text);
            cx.update(|window, cx| {
                set_test_syntax_provider(Rc::new(CStyleComments), cx);
                view.input.update(cx, |state, cx| {
                    for ch in typed.chars() {
                        state.replace_text_in_range(None, &ch.to_string(), window, cx);
                    }
                });
            });
            assert_cursors(&mut cx, &view.input, expected);
        };
        // KotlinPairMatcher.isPairedBracesAllowedBeforeType: whitespace,
        // comments, `:` `;` `,` `)` `]` `}` `{`.
        for (text, expected) in [
            ("foo|", "foo(|)"),
            ("foo| // x", "foo(|) // x"),
            ("foo|// x", "foo(|)// x"),
            ("foo|/* x */", "foo(|)/* x */"),
            ("foo| {}", "foo(|) {}"),
            ("foo|{}", "foo(|){}"),
            ("foo|, 1", "foo(|), 1"),
            ("foo|;", "foo(|);"),
            ("foo|: Int", "foo(|): Int"),
            ("foo|.bar", "foo(|.bar"),
            ("a|::b", "a(|::b"),
            ("a|= 1", "a(|= 1"),
            ("a|> b", "a(|> b"),
            ("a|bc", "a(|bc"),
            ("a|/ b", "a(|/ b"),
            ("\"s|\"", "\"s(|\""),
            ("// a|", "// a(|"),
        ] {
            typing(cx, "kotlin", text, "(", expected);
        }
        // Only when the new bracket has no match yet (BraceMatchingUtil.matchBrace).
        typing(cx, "kotlin", "foo|)", "(", "foo(|)");
        typing(cx, "kotlin", "f(a, g|)", "(", "f(a, g(|))");
        typing(cx, "kotlin", "if (x|) {}", "(", "if (x(|)) {}");
        typing(cx, "kotlin", "val s = \"(\"\nfoo|)", "(", "val s = \"(\"\nfoo(|)");
        typing(cx, "kotlin", "val s = \")\"\nfoo|", "(", "val s = \")\"\nfoo(|)");
        typing(cx, "java", "a[i|]", "[", "a[i[|]]");
        typing(cx, "java", "{ a[|}", "[", "{ a[[|]}");
        typing(cx, "kotlin", "a|{}", "[", "a[|]{}");
        typing(cx, "kotlin", "a|.b", "[", "a[|.b");
        // JavaBraceMatcher: whitespace, comments, `;` `,` `)` `]` `}` `{` `.`.
        for (text, expected) in [
            ("foo|", "foo(|)"),
            ("foo|// x", "foo(|)// x"),
            ("foo|{", "foo(|){"),
            ("foo|.bar()", "foo(|).bar()"),
            ("foo|, 1", "foo(|), 1"),
            ("a|: b", "a(|: b"),
            ("a|= 1", "a(|= 1"),
            ("a|.5", "a(|.5"),
            ("a|...", "a(|..."),
        ] {
            typing(cx, "java", text, "(", expected);
        }
        typing(cx, "java", "a|.b", "[", "a[|].b");
        // Other languages keep the generic rule.
        typing(cx, "rust", "a|= 1", "(", "a(|)= 1");
        typing(cx, "rust", "a|{", "(", "a(|{");
    }

    #[gpui::test]
    fn test_quote_pairs_like_intellij(cx: &mut TestAppContext) {
        let typing = |cx: &mut TestAppContext, language: &'static str, text: &str, typed: &str, expected: &str| {
            let view = InputView::<EditorMode>::build_with(cx, move |window, cx| {
                crate::input::EditorState::new(window, cx).language(language)
            });
            let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
            setup_cursors(&mut cx, &view.input, text);
            cx.update(|window, cx| {
                set_test_syntax_provider(Rc::new(CStyleComments), cx);
                view.input.update(cx, |state, cx| {
                    for ch in typed.chars() {
                        state.replace_text_in_range(None, &ch.to_string(), window, cx);
                    }
                });
            });
            assert_cursors(&mut cx, &view.input, expected);
        };
        // KotlinQuoteHandler: an opening quote is closed unless an
        // identifier character follows; what comes before doesn't matter.
        for (text, expected) in [
            ("foo(|)", "foo(\"|\")"),
            ("a + |", "a + \"|\""),
            ("|+ b", "\"|\"+ b"),
            ("|.x", "\"|\".x"),
            ("x|", "x\"|\""),
            ("|abc", "\"|abc"),
            ("|_a", "\"|_a"),
            ("// a|", "// a\"|"),
        ] {
            typing(cx, "kotlin", text, "\"", expected);
        }
        typing(cx, "kotlin", "c = |)", "'", "c = '|')");
        typing(cx, "kotlin", "c = |a", "'", "c = '|a");
        // JavaQuoteHandler.isAppropriateElementTypeForLiteral: only before
        // whitespace, a comment, a literal, `;` `,` `)` `]` `}`.
        for (text, expected) in [
            ("foo(|)", "foo(\"|\")"),
            ("a = |;", "a = \"|\";"),
            ("x|", "x\"|\""),
            ("|// c", "\"|\"// c"),
            ("|+ b", "\"|+ b"),
            ("|.x", "\"|.x"),
            ("|abc", "\"|abc"),
            ("|= 1", "\"|= 1"),
        ] {
            typing(cx, "java", text, "\"", expected);
        }
        typing(cx, "java", "c = |;", "'", "c = '|';");
        // Other languages keep the generic rule.
        typing(cx, "rust", "x|", "\"", "x\"|");
        typing(cx, "rust", "|+ b", "\"", "\"|+ b");
    }

    #[gpui::test]
    fn test_quotes_after_java_quote_test_cases(cx: &mut TestAppContext) {
        let typing = |cx: &mut TestAppContext, language: &'static str, text: &str, typed: char, expected: &str| {
            let view = InputView::<EditorMode>::build_with(cx, move |window, cx| {
                crate::input::EditorState::new(window, cx).language(language)
            });
            let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
            setup_cursors(&mut cx, &view.input, text);
            cx.update(|window, cx| {
                set_test_syntax_provider(Rc::new(CStyleComments), cx);
                view.input.update(cx, |state, cx| {
                    state.set_tab_size(crate::input::TabSize { tab_size: 4, hard_tabs: false }, cx);
                    state.set_code_continuation(Some("        ".into()));
                    state.replace_text_in_range(None, &typed.to_string(), window, cx);
                });
            });
            assert_cursors(&mut cx, &view.input, expected);
        };
        let c = |body: &str| format!("class C {{{{\n  {body}\n}}}}");
        // AbstractBasicJavaQuoteTest.
        for (before, after, typed) in [
            ("|", "\"|\"", '"'),
            ("|\"\"", "\"|\"\"\"", '"'),
            ("\"|\"", "\"\"|", '"'),
            ("\"text|\"", "\"text\"|", '"'),
            (" \"\\|\" ", " \"\\\"|\" ", '"'),
            (" \"\\\\|\" ", " \"\\\\\"| ", '"'),
            ("foo(|a);", "foo(\"|a);", '"'),
            ("\"Hello\"| world\";", "\"Hello\"\"| world\";", '"'),
            ("foo(P + |\"\\n\" + \"xxx\" + E)", "foo(P + \"|\"\"\\n\" + \"xxx\" + E)", '"'),
            (" \"|\" ", " \"'|\" ", '\''),
            ("/* | */", "/* '| */", '\''),
            (" split(text, '\\|); ", " split(text, '\\'|); ", '\''),
        ] {
            typing(cx, "java", &c(before), typed, &c(after));
        }
        // JavaQuoteTest: a third quote opens a text block
        // (JavaQuoteHandler.insertClosingQuote), unless one would close it.
        typing(cx, "java", &c("f(\"\"| + \"\"\"\n  .\"\"\")"), '"', &c("f(\"\"\"\n          |\"\"\" + \"\"\"\n  .\"\"\")"));
        typing(cx, "java", "    String s1 = \"\"|\n", '"', "    String s1 = \"\"\"\n            |\"\"\"\n");
        typing(cx, "java", "    String s1 = \"\"|\n    x = \"\"\";", '"', "    String s1 = \"\"\"|\n    x = \"\"\";");
        // KotlinQuoteHandler also steps over closing quotes only.
        typing(cx, "kotlin", "val a = |\"\"", '"', "val a = \"|\"\"\"");
        typing(cx, "kotlin", "val a = \"x|\"", '"', "val a = \"x\"|");
    }

    #[gpui::test]
    fn test_kotlin_string_template_brace_auto_closes(cx: &mut TestAppContext) {
        let view = InputView::<EditorMode>::build_with(cx, |window, cx| {
            crate::input::EditorState::new(window, cx).language("kotlin")
        });
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        setup_cursors(&mut cx, &view.input, "val s = \"$|\"");
        cx.update(|window, cx| {
            set_test_syntax_provider(Rc::new(CStyleComments), cx);
            view.input.update(cx, |state, cx| state.replace_text_in_range(None, "{", window, cx));
        });
        assert_cursors(&mut cx, &view.input, "val s = \"${|}\"");
        cx.update(|window, cx| {
            view.input.update(cx, |state, cx| {
                state.replace_text_in_range(None, "a", window, cx);
                state.replace_text_in_range(None, "}", window, cx);
            });
        });
        assert_cursors(&mut cx, &view.input, "val s = \"${a}|\"");
    }

    #[gpui::test]
    fn test_kotlin_typed_template_start_before_a_name(cx: &mut TestAppContext) {
        let typing = |cx: &mut TestAppContext, text: &str, typed: &str, expected: &str| {
            let view = InputView::<EditorMode>::build_with(cx, |window, cx| {
                crate::input::EditorState::new(window, cx).language("kotlin")
            });
            let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
            setup_cursors(&mut cx, &view.input, text);
            cx.update(|window, cx| {
                set_test_syntax_provider(Rc::new(CStyleComments), cx);
                view.input.update(cx, |state, cx| {
                    for ch in typed.chars() {
                        state.replace_text_in_range(None, &ch.to_string(), window, cx);
                    }
                });
            });
            assert_cursors(&mut cx, &view.input, expected);
        };
        // KotlinTypedHandlerTest.testTypeStringTemplateStart*: a `$` typed
        // just before closes the template, unless it is just `${name}`.
        typing(cx, "fun foo() { \"|something\" }", "${", "fun foo() { \"${|}something\" }");
        typing(cx, "val test = \"{ code |other }\"", "${", "val test = \"{ code ${|}other }\"");
        typing(cx, "val a = \"|bar + more}foo\"", "${", "val a = \"${|}bar + more}foo\"");
        typing(cx, "val a = \"|bar}foo\"", "${", "val a = \"${|bar}foo\"");
        // A `$` that was already there.
        typing(cx, "fun foo() { \"$|something\" }", "{", "fun foo() { \"${|something\" }");
        typing(cx, "fun foo() { \"$|\" }", "{", "fun foo() { \"${|}\" }");
    }

    #[gpui::test]
    fn test_kotlin_brace_before_a_nested_lambda_end(cx: &mut TestAppContext) {
        let typing = |cx: &mut TestAppContext, text: &str, expected: &str| {
            let view = InputView::<EditorMode>::build_with(cx, |window, cx| {
                crate::input::EditorState::new(window, cx).language("kotlin")
            });
            let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
            setup_cursors(&mut cx, &view.input, text);
            cx.update(|window, cx| {
                set_test_syntax_provider(Rc::new(CStyleComments), cx);
                view.input.update(cx, |state, cx| state.replace_text_in_range(None, "{", window, cx));
            });
            assert_cursors(&mut cx, &view.input, expected);
        };
        // KotlinTypedHandlerTest.testInsertSpaceAfterRightBraceOfNestedLambda.
        typing(cx, "val t = Array(100) { Array(200) |}", "val t = Array(100) { Array(200) {|} }");
        typing(cx, "list.forEach { if (it) |}", "list.forEach { if (it) {|} }");
        typing(cx, "run { try |}", "run { try {|} }");
        // Not a lambda's `}`, or not right before it.
        typing(cx, "fun f() { g(1) |}", "fun f() { g(1) {|}}");
        typing(cx, "val t = Array(100) { Array(200) | }", "val t = Array(100) { Array(200) {|} }");
        typing(cx, "val t = Array(100) { a |}", "val t = Array(100) { a {|}}");
    }

    #[gpui::test]
    fn test_enter_splits_a_control_statement_like_intellij(cx: &mut TestAppContext) {
        let press = |cx: &mut TestAppContext, language: &'static str, text: &str, expected: &str| {
            let view = InputView::<EditorMode>::build_with(cx, move |window, cx| {
                crate::input::EditorState::new(window, cx).language(language)
            });
            let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
            setup_cursors(&mut cx, &view.input, text);
            cx.update(|window, cx| {
                set_test_syntax_provider(Rc::new(CStyleComments), cx);
                view.input.update(cx, |state, cx| {
                    state.set_tab_size(crate::input::TabSize { tab_size: 4, hard_tabs: false }, cx);
                    state.set_code_continuation(Some("        ".into()));
                    state.enter(&Enter { secondary: false, shift: false }, window, cx);
                });
            });
            assert_cursors(&mut cx, &view.input, expected);
        };
        // Kotlin EnterHandler testData controlFlowConstructions: an unbraced
        // body goes a level in (Do2, ElseIf, While2).
        press(cx, "kotlin", "fun some() {\n    do| println() while (true)\n}", "fun some() {\n    do\n        |println() while (true)\n}");
        press(cx, "kotlin", "fun some() {\n    if (true)\n        true\n    else| if (false)\n        false\n}", "fun some() {\n    if (true)\n        true\n    else\n        |if (false)\n        false\n}");
        press(cx, "kotlin", "fun some() {\n    while (t > 0)| println(true)\n}", "fun some() {\n    while (t > 0)\n        |println(true)\n}");
        press(cx, "java", "class A {\n    void m() {\n        if (a)| b();\n    }\n}", "class A {\n    void m() {\n        if (a)\n            |b();\n    }\n}");
        // A condition a continuation in (IfBeforeCondition, WhileWithCondition).
        press(cx, "kotlin", "fun some() {\n    if |(3 > 5) {\n    }\n}", "fun some() {\n    if \n            |(3 > 5) {\n    }\n}");
        press(cx, "kotlin", "fun some() {\n    for |(i in 1..10) {\n    }\n}", "fun some() {\n    for \n            |(i in 1..10) {\n    }\n}");
        // Before a `{` or a comment (ElseWithBraceAndComment), or not a
        // control statement: as before.
        press(cx, "kotlin", "fun some() {\n    else| // smth\n    {\n    }\n}", "fun some() {\n    else\n    |// smth\n    {\n    }\n}");
        press(cx, "kotlin", "fun some() {\n    if (a) |{\n    }\n}", "fun some() {\n    if (a) \n    |{\n    }\n}");
        press(cx, "kotlin", "fun some() {\n    foo(a)| bar()\n}", "fun some() {\n    foo(a)\n    |bar()\n}");
    }

    /// Junction: Enter after an operator indents as Reformat Code does.
    #[gpui::test]
    fn test_enter_continues_a_binary_expression(cx: &mut TestAppContext) {
        let press = |cx: &mut TestAppContext, language: &'static str, text: &str, expected: &str| {
            let view = InputView::<EditorMode>::build_with(cx, move |window, cx| {
                crate::input::EditorState::new(window, cx).language(language)
            });
            let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
            setup_cursors(&mut cx, &view.input, text);
            cx.update(|window, cx| {
                set_test_syntax_provider(Rc::new(CStyleComments), cx);
                view.input.update(cx, |state, cx| {
                    state.set_tab_size(crate::input::TabSize { tab_size: 4, hard_tabs: false }, cx);
                    state.set_code_continuation(Some(if language == "java" { " ".repeat(8) } else { " ".repeat(4) }));
                    state.enter(&Enter { secondary: false, shift: false }, window, cx);
                });
            });
            assert_cursors(&mut cx, &view.input, expected);
        };
        let f = |body: &str| format!("fun f() {{\n{body}\n}}");
        // Kotlin's binary expressions continue twice.
        // (`|` marks the caret, so no `||` here.)
        for op in ["&&", "==", "!=", "<=", " >", " +", " -", " *", " /", " %", " to", " then"] {
            let line = format!("    val x = a{}{op}", if op.starts_with(' ') { "" } else { " " });
            press(cx, "kotlin", &f(&format!("{line}|")), &f(&format!("{line}\n            |")));
        }
        press(cx, "kotlin", &f("    val x =\n        a &&|"), &f("    val x =\n        a &&\n                |"));
        // The next operand stays beside; a condition's operands stay level.
        press(cx, "kotlin", &f("    val x = a &&\n            b &&|"), &f("    val x = a &&\n            b &&\n            |"));
        press(cx, "kotlin", &f("    if (\n        a &&|"), &f("    if (\n        a &&\n        |"));
        press(cx, "kotlin", &f("    if (a &&|"), &f("    if (a &&\n        |"));
        // Back to the statement's indent after its last operand.
        press(cx, "kotlin", &f("    val x = a then\n            b()|"), &f("    val x = a then\n            b()\n    |"));
        // Not an infix call: a name after `=` or `return`.
        press(cx, "kotlin", &f("    val x = step|"), &f("    val x = step\n    |"));
        press(cx, "kotlin", &f("    return to|"), &f("    return to\n    |"));
        // Java's continuation is already the double one.
        press(cx, "java", &f("    boolean x = a ==|"), &f("    boolean x = a ==\n            |"));
    }

    #[gpui::test]
    fn test_enter_after_java_enter_action_cases(cx: &mut TestAppContext) {
        let press = |cx: &mut TestAppContext, language: &'static str, text: &str, expected: &str| {
            let view = InputView::<EditorMode>::build_with(cx, move |window, cx| {
                crate::input::EditorState::new(window, cx).language(language)
            });
            let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
            setup_cursors(&mut cx, &view.input, text);
            cx.update(|window, cx| {
                set_test_syntax_provider(Rc::new(CStyleComments), cx);
                view.input.update(cx, |state, cx| {
                    state.set_tab_size(crate::input::TabSize { tab_size: 4, hard_tabs: false }, cx);
                    state.enter(&Enter { secondary: false, shift: false }, window, cx);
                });
            });
            assert_cursors(&mut cx, &view.input, expected);
        };
        // After a comment's `*/` (testAfterDocComment, testBetweenComments).
        press(
            cx,
            "java",
            "class Test {\n    /*\n     * */|void m() {}\n}",
            "class Test {\n    /*\n     * */\n    |void m() {}\n}",
        );
        press(cx, "java", "/*\n */|/**\n */\nclass C {}", "/*\n */\n|/**\n */\nclass C {}");
        press(cx, "kotlin", "    /**\n     * Doc.\n     */|", "    /**\n     * Doc.\n     */\n    |");
        // Javadoc parameter descriptions (testInsideJavadocParameter,
        // testFirstLineOfJavadocParameter).
        press(
            cx,
            "java",
            "    /**\n     * @param i  this is my |description\n     */",
            "    /**\n     * @param i  this is my \n     *           |description\n     */",
        );
        press(
            cx,
            "java",
            "    /**\n     * @param i  this is my description|\n     */",
            "    /**\n     * @param i  this is my description\n     *           |\n     */",
        );
        press(
            cx,
            "java",
            "/**\n * @throws IOException when| it fails\n */",
            "/**\n * @throws IOException when\n *                     |it fails\n */",
        );
        // Not in the tag's name, not @return, not Kotlin.
        press(cx, "java", "/**\n * @param ab| c\n */", "/**\n * @param ab\n * |c\n */");
        press(cx, "java", "/**\n * @return the| value\n */", "/**\n * @return the\n * |value\n */");
        press(cx, "kotlin", "/**\n * @param foo bar| baz\n */", "/**\n * @param foo bar\n * |baz\n */");
    }

    #[gpui::test]
    fn test_enter_splits_strings(cx: &mut TestAppContext) {
        let press = |cx: &mut TestAppContext, language: &'static str, text: &str, expected: &str| {
            let view = InputView::<EditorMode>::build_with(cx, move |window, cx| {
                crate::input::EditorState::new(window, cx).language(language)
            });
            let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
            setup_cursors(&mut cx, &view.input, text);
            cx.update(|window, cx| {
                set_test_syntax_provider(Rc::new(CStyleComments), cx);
                view.input.update(cx, |state, cx| {
                    state.set_tab_size(crate::input::TabSize { tab_size: 4, hard_tabs: false }, cx);
                    state.set_code_continuation(Some(" ".repeat(8)));
                    state.enter(&Enter { secondary: false, shift: false }, window, cx);
                });
            });
            assert_cursors(&mut cx, &view.input, expected);
        };
        // Kotlin's SplitStringByEnter* (with the continuation indent of 8).
        press(cx, "kotlin", "val s = \"foo|bar\"", "val s = \"foo\" +\n        \"|bar\"");
        press(cx, "kotlin", "val l = \"foo|bar\".length()", "val l = (\"foo\" +\n        \"|bar\").length()");
        press(cx, "kotlin", "val s = \"foo|\\nbar\"", "val s = \"foo\" +\n        \"|\\nbar\"");
        press(cx, "kotlin", "val s = \"foo|$bar\"", "val s = \"foo\" +\n        \"|$bar\"");
        press(cx, "kotlin", "val s = \"|\"", "val s = \"\" +\n        \"|\"");
        press(
            cx,
            "kotlin",
            "val l = (\"asdf\" + \"foo|bar\").length()",
            "val l = (\"asdf\" + \"foo\" +\n        \"|bar\").length()",
        );
        // Java, inside an escape, and a line that already goes on from a `+`.
        press(cx, "java", "    s = \"a\\|nb\";", "    s = \"a\\n\" +\n            \"|b\";");
        press(cx, "java", "s = \"a\" +\n        \"b|c\";", "s = \"a\" +\n        \"b\" +\n        \"|c\";");
        // Not in a string's text: Enter as usual.
        press(cx, "kotlin", "val s = \"a\"|", "val s = \"a\"\n|");
        press(cx, "sql", "s = 'a|b'", "s = 'a\n|b'");
    }

    #[gpui::test]
    fn test_tab_out_of_an_inserted_pair(cx: &mut TestAppContext) {
        let view = InputView::<EditorMode>::new(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        setup_cursors(&mut cx, &view.input, "f|");
        cx.update(|window, cx| {
            view.input.update(cx, |state, cx| {
                state.replace_text_in_range(None, "(", window, cx);
                state.replace_text_in_range(None, "x", window, cx);
                state.indent_inline(&IndentInline, window, cx);
            });
        });
        assert_cursors(&mut cx, &view.input, "f(x)|");
        // A closer the editor didn't insert: Tab indents as usual.
        setup_cursors(&mut cx, &view.input, "f(|)");
        cx.update(|window, cx| {
            view.input.update(cx, |state, cx| {
                state.indent_inline(&IndentInline, window, cx);
            });
        });
        view.input.read_with(&cx, |state, _| assert_ne!(state.cursor(), 3));
        // Turned off.
        setup_cursors(&mut cx, &view.input, "f|");
        cx.update(|window, cx| {
            view.input.update(cx, |state, cx| {
                state.set_tab_out(false);
                state.replace_text_in_range(None, "(", window, cx);
                state.indent_inline(&IndentInline, window, cx);
            });
        });
        view.input.read_with(&cx, |state, _| assert_ne!(state.cursor(), 3));
    }

    #[gpui::test]
    fn test_auto_close_skip_over_closer(cx: &mut TestAppContext) {
        let view = InputView::<EditorMode>::new(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        setup_cursors(&mut cx, &view.input, "(|)");
        cx.update(|window, cx| {
            view.input.update(cx, |state, cx| {
                state.replace_text_in_range(None, ")", window, cx);
            });
        });
        // No duplicate closer, cursor moves past the existing one.
        assert_cursors(&mut cx, &view.input, "()|");
        // Selection must be collapsed, not covering blank space.
        view.input.read_with(&cx, |state, _| {
            assert!(state.active_selection().is_empty());
        });
    }

    /// A tag's names, found the simple way: `<name` and `</name>`.
    fn test_linked_tags() -> LinkedNames {
        LinkedNames {
            find: std::rc::Rc::new(|text: &Rope, caret: usize| {
                let s = text.to_string();
                let lt = s[..caret].rfind('<')?;
                let start = if s[lt + 1..].starts_with('/') { lt + 2 } else { lt + 1 };
                if !s[start..caret].chars().all(char::is_alphanumeric) {
                    return None;
                }
                let end = caret + s[caret..].find(|c: char| !c.is_alphanumeric())?;
                let name = &s[start..end];
                let other = if start == lt + 1 {
                    end + s[end..].find(&format!("</{name}>"))? + 2
                } else {
                    s[..lt].rfind(&format!("<{name}"))? + 1
                };
                Some((start..end, other..other + name.len()))
            }),
            is_name_char: char::is_alphanumeric,
        }
    }

    /// Junction: IntelliJ's XmlSyncTagCommunityTest.
    #[gpui::test]
    fn test_linked_names_change_together(cx: &mut TestAppContext) {
        let view = InputView::<EditorMode>::new(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        let input = view.input;
        let typed = |cx: &mut VisualTestContext, text: &'static str| {
            cx.update(|window, cx| input.update(cx, |state, cx| state.replace_text_in_range(None, text, window, cx)));
        };
        let back = |cx: &mut VisualTestContext| cx.update(|window, cx| input.update(cx, |state, cx| state.backspace(&Backspace, window, cx)));
        cx.update(|_, cx| input.update(cx, |state, _| state.set_linked_names(Some(test_linked_tags()))));
        // testStartToEnd, testEndToStart.
        setup_cursors(&mut cx, &input, "<div|></div>");
        typed(&mut cx, "v");
        assert_cursors(&mut cx, &input, "<divv|></divv>\n");
        setup_cursors(&mut cx, &input, "<div></div|>");
        typed(&mut cx, "v");
        assert_cursors(&mut cx, &input, "<divv></divv|>\n");
        // testUndo: both names come back.
        cx.update(|window, cx| input.update(cx, |state, cx| state.undo(&Undo, window, cx)));
        input.read_with(&cx, |state, _| assert_eq!(state.value(), "<div></div>\n"));
        // testLastCharDeleted, then a new name: still linked.
        setup_cursors(&mut cx, &input, "<div|></div>");
        back(&mut cx);
        back(&mut cx);
        back(&mut cx);
        assert_cursors(&mut cx, &input, "<|></>\n");
        typed(&mut cx, "b");
        assert_cursors(&mut cx, &input, "<b|></b>\n");
        // testLastCharDeletedAndNewAdded.
        setup_cursors(&mut cx, &input, "<a| alt='x'></a>");
        back(&mut cx);
        typed(&mut cx, "b");
        assert_cursors(&mut cx, &input, "<b| alt='x'></b>\n");
        // testSelection.
        setup_cursors(&mut cx, &input, "<div></div>");
        cx.update(|_, cx| input.update(cx, |state, _| state.set_selection(1, 4)));
        typed(&mut cx, "b");
        assert_cursors(&mut cx, &input, "<b|></b>\n");
        // testSpace: a space ends the link.
        setup_cursors(&mut cx, &input, "<div|></div>");
        typed(&mut cx, " ");
        typed(&mut cx, "v");
        assert_cursors(&mut cx, &input, "<div v|></div>\n");
        // testRecommence: names that differ stay apart until they match.
        setup_cursors(&mut cx, &input, "<divv|></div>");
        back(&mut cx);
        typed(&mut cx, "d");
        assert_cursors(&mut cx, &input, "<divd|></divd>\n");
        // Text between tags is no name.
        setup_cursors(&mut cx, &input, "<a>x|</a>");
        typed(&mut cx, "y");
        assert_cursors(&mut cx, &input, "<a>xy|</a>\n");
    }

    /// Junction: IntelliJ links a name at every caret.
    #[gpui::test]
    fn test_linked_names_at_every_caret(cx: &mut TestAppContext) {
        let view = InputView::<EditorMode>::new(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        let input = view.input;
        let typed = |cx: &mut VisualTestContext, text: &'static str| {
            cx.update(|window, cx| input.update(cx, |state, cx| state.replace_text_in_range(None, text, window, cx)));
        };
        let back = |cx: &mut VisualTestContext| cx.update(|window, cx| input.update(cx, |state, cx| state.backspace(&Backspace, window, cx)));
        cx.update(|_, cx| input.update(cx, |state, _| state.set_linked_names(Some(test_linked_tags()))));
        setup_cursors(&mut cx, &input, "<div|></div>\n<span|></span>");
        typed(&mut cx, "x");
        assert_cursors(&mut cx, &input, "<divx|></divx>\n<spanx|></spanx>\n");
        // One undo puts every name back.
        cx.update(|window, cx| input.update(cx, |state, cx| state.undo(&Undo, window, cx)));
        input.read_with(&cx, |state, _| assert_eq!(state.value(), "<div></div>\n<span></span>\n"));
        // A word typed in is one undo step, as unlinked typing.
        setup_cursors(&mut cx, &input, "<div|></div>\n<span|></span>");
        typed(&mut cx, "x");
        typed(&mut cx, "y");
        cx.update(|window, cx| input.update(cx, |state, cx| state.undo(&Undo, window, cx)));
        input.read_with(&cx, |state, _| assert_eq!(state.value(), "<div></div>\n<span></span>\n"));
        setup_cursors(&mut cx, &input, "<div|></div>");
        typed(&mut cx, "x");
        typed(&mut cx, "y");
        cx.update(|window, cx| input.update(cx, |state, cx| state.undo(&Undo, window, cx)));
        input.read_with(&cx, |state, _| assert_eq!(state.value(), "<div></div>\n"));
        // End tags lead too, and stay linked through empty names.
        setup_cursors(&mut cx, &input, "<ab></ab|>\n<cd></cd|>");
        back(&mut cx);
        back(&mut cx);
        assert_cursors(&mut cx, &input, "<></|>\n<></|>\n");
        typed(&mut cx, "p");
        assert_cursors(&mut cx, &input, "<p></p|>\n<p></p|>\n");
        // A caret outside a name types as usual.
        setup_cursors(&mut cx, &input, "<a|></a>\nb|");
        typed(&mut cx, "x");
        assert_cursors(&mut cx, &input, "<ax|></ax>\nbx|\n");
        // Both names of one tag edited by hand: no name changes twice.
        setup_cursors(&mut cx, &input, "<a|></a|>");
        typed(&mut cx, "x");
        assert_cursors(&mut cx, &input, "<ax|></ax|>\n");
        // Two carets in one name: neither links.
        setup_cursors(&mut cx, &input, "<a|b|></ab>");
        typed(&mut cx, "x");
        assert_cursors(&mut cx, &input, "<ax|bx|></ab>\n");
    }

    /// Junction: a hook that drops the keystroke wins over stepping over
    /// the closer, as IntelliJ's XmlEqTypedHandler drops a `"` typed right
    /// after the quotes `=` added.
    #[gpui::test]
    fn test_typed_hook_drops_a_closer_before_step_over(cx: &mut TestAppContext) {
        let view = InputView::<EditorMode>::new(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        setup_cursors(&mut cx, &view.input, "f(|) g()");
        cx.update(|window, cx| {
            view.input.update(cx, |state, cx| {
                let hook: TypedHook = std::rc::Rc::new(|_: &Rope, caret: usize, typed: &str| {
                    (typed == ")" && caret == 2).then(|| TypedEdit { before: 0, text: String::new(), replaces: 0, caret: 0 })
                });
                state.set_typed_hook(Some(hook));
                state.replace_text_in_range(None, ")", window, cx);
                assert_eq!(state.value(), "f() g()\n");
                assert_eq!(state.cursor(), 2);
                // Elsewhere the closer steps over as before.
                state.set_cursor_to(6);
                state.replace_text_in_range(None, ")", window, cx);
                assert_eq!(state.value(), "f() g()\n");
                assert_eq!(state.cursor(), 7);
            });
        });
    }

    #[gpui::test]
    fn test_auto_close_no_pair_inside_word(cx: &mut TestAppContext) {
        let view = InputView::<EditorMode>::new(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        setup_cursors(&mut cx, &view.input, "don|");
        cx.update(|window, cx| {
            view.input.update(cx, |state, cx| {
                state.replace_text_in_range(None, "'", window, cx);
            });
        });
        // Contraction: no auto-close.
        assert_cursors(&mut cx, &view.input, "don'|");
    }

    #[gpui::test]
    fn test_auto_close_quote_after_cjk(cx: &mut TestAppContext) {
        let view = InputView::<EditorMode>::new(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        // Unicode-safe previous-char lookup: must not panic on multi-byte prefix.
        // CJK counts as word-like, so no pairing — single quote inserted.
        setup_cursors(&mut cx, &view.input, "中|");
        cx.update(|window, cx| {
            view.input.update(cx, |state, cx| {
                state.replace_text_in_range(None, "'", window, cx);
            });
        });
        assert_cursors(&mut cx, &view.input, "中'|");
    }

    #[gpui::test]
    fn test_auto_close_closer_skips_at_string_end(cx: &mut TestAppContext) {
        let view = InputView::<EditorMode>::new(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        // Cursor before existing closing quote: typing `"` skips past it.
        setup_cursors(&mut cx, &view.input, "\"hello|\"");
        cx.update(|window, cx| {
            view.input.update(cx, |state, cx| {
                state.replace_text_in_range(None, "\"", window, cx);
            });
        });
        assert_cursors(&mut cx, &view.input, "\"hello\"|");
        view.input.read_with(&cx, |state, _| {
            assert!(state.active_selection().is_empty());
        });
    }

    #[gpui::test]
    fn test_backspace_pair_with_cjk_prefix(cx: &mut TestAppContext) {
        let view = InputView::<EditorMode>::new(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        // UTF-16 conversion: deleting `()` after CJK must not touch neighbors.
        setup_cursors(&mut cx, &view.input, "中(|)abc");
        cx.update(|window, cx| {
            view.input
                .update(cx, |state, cx| state.backspace(&Backspace, window, cx));
        });
        assert_cursors(&mut cx, &view.input, "中|abc");
    }

    #[test]
    fn test_surround_selection_text() {
        let wrap = |selected: &str, typed: &str| surround_selection_text(selected, typed);
        assert_eq!(wrap("a + b", "(").as_deref(), Some("(a + b)"));
        assert_eq!(wrap("name", "\"").as_deref(), Some("\"name\""));
        assert_eq!(wrap("x", "`").as_deref(), Some("`x`"));
        assert_eq!(wrap("x", "<").as_deref(), Some("<x>"));
        // Delimiters already there are swapped for the typed ones.
        assert_eq!(wrap("\"name\"", "'").as_deref(), Some("'name'"));
        assert_eq!(wrap("[a]", "(").as_deref(), Some("(a)"));
        assert_eq!(wrap("(a)", "(").as_deref(), Some("((a))"));
        assert_eq!(wrap("(a)(b)", "[").as_deref(), Some("[(a)(b)]"));
        // Not a delimiter, or `<` over a comparison: the selection is replaced.
        assert_eq!(wrap("x", "a"), None);
        assert_eq!(wrap("x", ")"), None);
        assert_eq!(wrap(">=", "<"), None);
        assert_eq!(wrap("", "("), None);
    }

    #[gpui::test]
    fn test_smart_home_and_end(cx: &mut TestAppContext) {
        let view = InputView::<EditorMode>::new(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        let mut press = |text: &str, home: bool, expected: &str| {
            setup_cursors(&mut cx, &view.input, text);
            cx.update(|window, cx| {
                view.input.update(cx, |state, cx| {
                    if home {
                        state.home(&MoveHome, window, cx);
                    } else {
                        state.end(&MoveEnd, window, cx);
                    }
                });
            });
            assert_cursors(&mut cx, &view.input, expected);
        };
        // Home: the line's text, then column 0, then the text again.
        press("a {\n    b|c\n}", true, "a {\n    |bc\n}");
        press("a {\n    |bc\n}", true, "a {\n|    bc\n}");
        press("a {\n|    bc\n}", true, "a {\n    |bc\n}");
        press("a {\n  | bc\n}", true, "a {\n|   bc\n}");
        // A blank line: column 0, then the indent of the line above.
        press("a {\n    b\n  |  \n}", true, "a {\n    b\n|    \n}");
        press("a {\n    b\n|    \n}", true, "a {\n    b\n    |\n}");
        press("a {\n    b\n|\n}", true, "a {\n    b\n|\n}");
        // End: before the trailing whitespace, then the line's end.
        press("a|b  \nc", false, "ab|  \nc");
        press("ab|  \nc", false, "ab  |\nc");
        press("ab |  \nc", false, "ab|   \nc");
        press("|ab\nc", false, "ab|\nc");
    }

    #[gpui::test]
    fn test_enter_split_respects_smart_indent_off(cx: &mut TestAppContext) {
        let view = InputView::<EditorMode>::new(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        setup_cursors(&mut cx, &view.input, "{|}");
        cx.update(|window, cx| {
            view.input.update(cx, |state, cx| {
                state.set_smart_indent(false, window, cx);
                state.enter(
                    &Enter {
                        secondary: false,
                        shift: false,
                    },
                    window,
                    cx,
                );
            });
        });
        // Smart indent controls both structural splitting and extra indentation.
        assert_cursors(&mut cx, &view.input, "{\n|}");
    }

    #[gpui::test]
    fn test_enter_split_is_independent_of_auto_close(cx: &mut TestAppContext) {
        let view = InputView::<EditorMode>::new(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        setup_cursors(&mut cx, &view.input, "{|}");
        cx.update(|window, cx| {
            view.input.update(cx, |state, cx| {
                state.set_auto_close(false, window, cx);
                state.enter(
                    &Enter {
                        secondary: false,
                        shift: false,
                    },
                    window,
                    cx,
                );
            });
        });
        // Disabling automatic insertion does not disable structural indentation.
        assert_cursors(&mut cx, &view.input, "{\n  |\n}");
    }

    #[gpui::test]
    fn test_language_config_applies_before_render_and_on_language_change(cx: &mut TestAppContext) {
        use crate::input::{AutoClosingPair, set_language_config};
        let view = InputView::<EditorMode>::new(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        cx.update(|window, cx| {
            set_language_config(
                "alpha",
                LanguageConfig::default().auto_closing_pairs([AutoClosingPair::new("«", "»")]),
                cx,
            );
            set_language_config(
                "beta",
                LanguageConfig::default().auto_closing_pairs([AutoClosingPair::new("‹", "›")]),
                cx,
            );
            let first = cx.new(|cx| EditorState::new(window, cx).language("ALPHA"));
            let second = cx.new(|cx| EditorState::new(window, cx).language("beta"));
            first.update(cx, |state, cx| {
                state.replace_text_in_range(None, "«", window, cx);
                assert_eq!(state.text().to_string(), "«»");
                state.set_value("", window, cx);
                state.set_smart_indent(false, window, cx);
                state.set_highlighter("beta", cx);
                assert!(!state.mode.is_smart_indent());
                state.replace_text_in_range(None, "‹", window, cx);
                assert_eq!(state.text().to_string(), "‹›");
                state.set_value("", window, cx);
                state.set_highlighter("unknown", cx);
                state.replace_text_in_range(None, "(", window, cx);
                assert_eq!(state.text().to_string(), "()");
            });
            second.update(cx, |state, cx| {
                state.replace_text_in_range(None, "‹", window, cx);
                assert_eq!(state.text().to_string(), "‹›");
            });
        });
    }

    #[gpui::test]
    fn test_language_service_replacement_updates_syntax_without_render(cx: &mut TestAppContext) {
        use crate::input::{LanguageProvider, SyntaxContextProvider, set_language_provider};
        struct StringLanguages(Rc<Cell<usize>>);
        impl LanguageProvider for StringLanguages {
            fn syntax_context_provider(&self, _: &str) -> Option<Rc<dyn SyntaxContextProvider>> {
                self.0.set(self.0.get() + 1);
                Some(Rc::new(StringAllProvider))
            }
        }
        struct CodeLanguages;
        impl LanguageProvider for CodeLanguages {}
        let view = InputView::<EditorMode>::new(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        cx.update(|window, cx| {
            let creations = Rc::new(Cell::new(0));
            set_language_provider(Rc::new(StringLanguages(creations.clone())), cx);
            view.input.update(cx, |state, cx| {
                state.replace_text_in_range(None, "(", window, cx);
                state.replace_text_in_range(None, "[", window, cx);
                assert_eq!(state.text().to_string(), "([");
                assert_eq!(
                    creations.get(),
                    1,
                    "retain the document provider between edits"
                );
            });
            set_language_provider(Rc::new(CodeLanguages), cx);
            view.input.update(cx, |state, cx| {
                state.replace_text_in_range(None, "{", window, cx);
                assert_eq!(state.text().to_string(), "([{}");
            });
        });
    }

    #[gpui::test]
    fn test_language_config_updates_existing_editors(cx: &mut TestAppContext) {
        use crate::input::{AutoClosingPair, set_language_config};
        let view = InputView::<EditorMode>::new(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        setup_cursors(&mut cx, &view.input, "|");
        cx.update(|window, cx| {
            view.input.update(cx, |state, cx| {
                state.set_highlighter("CUSTOM", cx);
                state.set_auto_close(false, window, cx);
                state.set_smart_indent(false, window, cx);
            });
            set_language_config(
                "custom",
                LanguageConfig::default().auto_closing_pairs([AutoClosingPair::new("«", "»")]),
                cx,
            );
            // Batched registrations must update every affected language.
            set_language_config("other", LanguageConfig::default(), cx);
            view.input.update(cx, |state, cx| {
                assert!(!state.mode.is_auto_close());
                assert!(!state.mode.is_smart_indent());
                state.set_auto_close(true, window, cx);
                state.replace_text_in_range(None, "«", window, cx);
            });
        });
        assert_cursors(&mut cx, &view.input, "«|»");
    }

    #[gpui::test]
    fn test_auto_close_before_is_language_configurable(cx: &mut TestAppContext) {
        let view = InputView::<EditorMode>::new(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        setup_cursors(&mut cx, &view.input, "|word");
        cx.update(|window, cx| {
            view.input.update(cx, |state, cx| {
                state.replace_text_in_range(None, "(", window, cx)
            });
        });
        assert_cursors(&mut cx, &view.input, "(|word");
        setup_cursors(&mut cx, &view.input, "|word");
        cx.update(|window, cx| {
            view.input.update(cx, |state, cx| {
                crate::input::set_language_config(
                    state.language_name(),
                    LanguageConfig::default().auto_close_before("w"),
                    cx,
                );
                state.replace_text_in_range(None, "(", window, cx);
            });
        });
        assert_cursors(&mut cx, &view.input, "(|)word");
    }

    #[gpui::test]
    fn test_pair_context_restrictions_are_per_pair(cx: &mut TestAppContext) {
        use crate::input::{AutoClosingPair, SyntaxContext};
        let view = InputView::<EditorMode>::new(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        setup_cursors(&mut cx, &view.input, "|");
        cx.update(|window, cx| {
            view.input.update(cx, |state, cx| {
                set_test_syntax_provider(std::rc::Rc::new(CommentAllProvider), cx);
                crate::input::set_language_config(
                    state.language_name(),
                    LanguageConfig::default().auto_closing_pairs([
                        AutoClosingPair::new("(", ")").not_in([SyntaxContext::String]),
                        AutoClosingPair::new("[", "]").not_in([SyntaxContext::Comment]),
                    ]),
                    cx,
                );
                state.replace_text_in_range(None, "(", window, cx);
                state.replace_text_in_range(None, "[", window, cx);
            });
        });
        assert_cursors(&mut cx, &view.input, "([|)");
    }

    #[gpui::test]
    fn test_multichar_delimiters_insert_delete_and_skip(cx: &mut TestAppContext) {
        use crate::input::{AutoClosingPair, SyntaxContext};
        struct BlockComment;
        impl crate::input::SyntaxContextProvider for BlockComment {
            fn context_at(&self, text: &ropey::Rope, _: usize) -> SyntaxContext {
                if text.to_string().contains("/*") {
                    SyntaxContext::Comment
                } else {
                    SyntaxContext::Code
                }
            }
        }
        let view = InputView::<EditorMode>::new(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        setup_cursors(&mut cx, &view.input, "|");
        cx.update(|window, cx| {
            view.input.update(cx, |state, cx| {
                set_test_syntax_provider(std::rc::Rc::new(BlockComment), cx);
                crate::input::set_language_config(
                    state.language_name(),
                    LanguageConfig::default()
                        .auto_closing_pairs([AutoClosingPair::new("/*", "*/")
                            .not_in([SyntaxContext::String, SyntaxContext::Comment])]),
                    cx,
                );
                state.replace_text_in_range(None, "/", window, cx);
                state.replace_text_in_range(None, "*", window, cx);
            });
        });
        assert_cursors(&mut cx, &view.input, "/*|*/");
        cx.update(|window, cx| {
            view.input
                .update(cx, |state, cx| state.backspace(&Backspace, window, cx));
        });
        assert_cursors(&mut cx, &view.input, "|");
        cx.update(|window, cx| {
            view.input.update(cx, |state, cx| {
                state.undo(&Undo, window, cx);
                state.replace_text_in_range(None, "*", window, cx);
                state.replace_text_in_range(None, "/", window, cx);
            });
        });
        assert_cursors(&mut cx, &view.input, "/**/|");
    }

    #[gpui::test]
    fn test_auto_closed_pairs_fallback_and_explicit_disable(cx: &mut TestAppContext) {
        use crate::input::BracketPair;
        let view = InputView::<EditorMode>::new(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        setup_cursors(&mut cx, &view.input, "|");
        cx.update(|window, cx| {
            view.input.update(cx, |state, cx| {
                let mut rules = LanguageConfig::default().brackets([BracketPair::new("«", "»")]);
                rules.auto_closing_pairs = None;
                crate::input::set_language_config(state.language_name(), rules.clone(), cx);
                state.replace_text_in_range(None, "«", window, cx);
                crate::input::set_language_config(
                    state.language_name(),
                    rules.auto_closing_pairs([]),
                    cx,
                );
                state.replace_text_in_range(None, "«", window, cx);
            });
        });
        assert_cursors(&mut cx, &view.input, "««|»");
    }

    #[gpui::test]
    fn test_undo_open_composition_preserves_generated_pairs(cx: &mut TestAppContext) {
        use crate::input::{AutoClosingPair, SyntaxContext};
        let view = InputView::<EditorMode>::new(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        setup_cursors(&mut cx, &view.input, "|");
        cx.update(|window, cx| {
            view.input.update(cx, |state, cx| {
                crate::input::set_language_config(
                    state.language_name(),
                    LanguageConfig::default()
                        .auto_closing_pairs([
                            AutoClosingPair::new("/*", "*/").not_in([SyntaxContext::Comment])
                        ]),
                    cx,
                );
                state.replace_text_in_range(None, "/", window, cx);
                state.replace_text_in_range(None, "*", window, cx);
                set_test_syntax_provider(std::rc::Rc::new(CommentAllProvider), cx);
                state.replace_and_mark_text_in_range(None, "x", Some(1..1), window, cx);
                state.undo(&Undo, window, cx);
                state.replace_text_in_range(None, "*", window, cx);
                state.replace_text_in_range(None, "/", window, cx);
            });
        });
        assert_cursors(&mut cx, &view.input, "/**/|");
    }

    #[gpui::test]
    fn test_undo_does_not_promote_literal_comment_delimiters(cx: &mut TestAppContext) {
        use crate::input::{AutoClosingPair, SyntaxContext};
        let view = InputView::<EditorMode>::new(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        setup_cursors(&mut cx, &view.input, "/*|*/");
        cx.update(|window, cx| {
            view.input.update(cx, |state, cx| {
                set_test_syntax_provider(std::rc::Rc::new(CommentAllProvider), cx);
                crate::input::set_language_config(
                    state.language_name(),
                    LanguageConfig::default()
                        .auto_closing_pairs([
                            AutoClosingPair::new("/*", "*/").not_in([SyntaxContext::Comment])
                        ]),
                    cx,
                );
                state.delete_to_end_of_line(&DeleteToEndOfLine, window, cx);
                state.undo(&Undo, window, cx);
                state.backspace(&Backspace, window, cx);
            });
        });
        assert_cursors(&mut cx, &view.input, "/|*/");
    }

    #[gpui::test]
    fn test_multiple_generated_pairs_retain_their_identity(cx: &mut TestAppContext) {
        use crate::input::{AutoClosingPair, SyntaxContext};
        struct CommentScope;
        impl crate::input::SyntaxContextProvider for CommentScope {
            fn context_at(&self, text: &ropey::Rope, offset: usize) -> SyntaxContext {
                if text
                    .to_string()
                    .find("*/")
                    .is_some_and(|end| offset < end + 2)
                {
                    SyntaxContext::Comment
                } else {
                    SyntaxContext::Code
                }
            }
        }
        let view = InputView::<EditorMode>::new(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        setup_cursors(&mut cx, &view.input, "|");
        cx.update(|window, cx| {
            view.input.update(cx, |state, cx| {
                set_test_syntax_provider(std::rc::Rc::new(CommentScope), cx);
                crate::input::set_language_config(
                    state.language_name(),
                    LanguageConfig::default().auto_closing_pairs([
                        AutoClosingPair::new("/*", "*/").not_in([SyntaxContext::Comment]),
                        AutoClosingPair::new("(", ")").not_in([SyntaxContext::Comment]),
                    ]),
                    cx,
                );
                state.replace_text_in_range(None, "/", window, cx);
                state.replace_text_in_range(None, "*", window, cx);
                state.set_selected_range(4..4, cx);
                state.replace_text_in_range(None, "(", window, cx);
                state.set_selected_range(2..2, cx);
                state.replace_text_in_range(None, "*", window, cx);
                state.replace_text_in_range(None, "/", window, cx);
            });
        });
        assert_cursors(&mut cx, &view.input, "/**/|()");
        cx.update(|window, cx| {
            view.input.update(cx, |state, cx| {
                state.set_selected_range(2..2, cx);
                state.backspace(&Backspace, window, cx);
                state.undo(&Undo, window, cx);
                state.redo(&Redo, window, cx);
            });
        });
        assert_cursors(&mut cx, &view.input, "|()");
    }

    #[gpui::test]
    fn test_replacing_generated_opener_invalidates_the_pair(cx: &mut TestAppContext) {
        use crate::input::{AutoClosingPair, SyntaxContext};
        let view = InputView::<EditorMode>::new(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        setup_cursors(&mut cx, &view.input, "|");
        cx.update(|window, cx| {
            view.input.update(cx, |state, cx| {
                crate::input::set_language_config(
                    state.language_name(),
                    LanguageConfig::default()
                        .auto_closing_pairs([
                            AutoClosingPair::new("/*", "*/").not_in([SyntaxContext::Comment])
                        ]),
                    cx,
                );
                state.replace_text_in_range(None, "/", window, cx);
                state.replace_text_in_range(None, "*", window, cx);
                state.replace_text_in_range(Some(0..2), "//", window, cx);
                set_test_syntax_provider(std::rc::Rc::new(CommentAllProvider), cx);
                state.replace_text_in_range(None, "*", window, cx);
            });
        });
        assert_cursors(&mut cx, &view.input, "//*|*/");
    }

    #[gpui::test]
    fn test_configuration_preserves_compiled_regex_options(cx: &mut TestAppContext) {
        use crate::input::IndentationRules;
        let view = InputView::<EditorMode>::new(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        setup_cursors(&mut cx, &view.input, "BEGIN|");
        cx.update(|window, cx| {
            view.input.update(cx, |state, cx| {
                let rules = |insensitive| {
                    LanguageConfig::default().indentation_rules(IndentationRules::new(
                        regex::RegexBuilder::new("begin$")
                            .case_insensitive(insensitive)
                            .build()
                            .unwrap(),
                        regex::Regex::new("^end").unwrap(),
                    ))
                };
                crate::input::set_language_config(state.language_name(), rules(false), cx);
                crate::input::set_language_config(state.language_name(), rules(true), cx);
                state.enter(
                    &Enter {
                        secondary: false,
                        shift: false,
                    },
                    window,
                    cx,
                );
            });
        });
        assert_cursors(&mut cx, &view.input, "BEGIN\n  |");
    }

    #[gpui::test]
    fn test_indent_patterns_are_applied_on_enter(cx: &mut TestAppContext) {
        use crate::input::IndentationRules;
        let view = InputView::<EditorMode>::new(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        let rules = LanguageConfig::default().indentation_rules(IndentationRules::new(
            regex::Regex::new(r"\bbegin\s*$").unwrap(),
            regex::Regex::new(r"^\s*end\b").unwrap(),
        ));
        for (before, expected) in [("begin|", "begin\n  |"), ("  |end", "  \n|end")] {
            setup_cursors(&mut cx, &view.input, before);
            cx.update(|window, cx| {
                view.input.update(cx, |state, cx| {
                    crate::input::set_language_config(state.language_name(), rules.clone(), cx);
                    state.enter(
                        &Enter {
                            secondary: false,
                            shift: false,
                        },
                        window,
                        cx,
                    );
                });
            });
            assert_cursors(&mut cx, &view.input, expected);
        }
    }

    #[gpui::test]
    fn test_custom_language_config(cx: &mut TestAppContext) {
        let view = InputView::<EditorMode>::new(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        cx.update(|_window, cx| {
            view.input.update(cx, |state, cx| {
                crate::input::set_language_config(
                    state.language_name(),
                    crate::input::language_config::LanguageConfig::default()
                        .brackets([crate::input::BracketPair::new("«", "»")])
                        .auto_closing_pairs([crate::input::AutoClosingPair::new("«", "»")]),
                    cx,
                );
            });
        });
        // Custom pair closes.
        setup_cursors(&mut cx, &view.input, "|");
        cx.update(|window, cx| {
            view.input.update(cx, |state, cx| {
                state.replace_text_in_range(None, "«", window, cx);
            });
        });
        assert_cursors(&mut cx, &view.input, "«|»");
        // Default `(` no longer pairs under custom rules.
        cx.update(|window, cx| {
            view.input.update(cx, |state, cx| {
                state.set_value("\n", window, cx);
                state.set_selected_range(0..0, cx);
                state.replace_text_in_range(None, "(", window, cx);
            });
        });
        assert_cursors(&mut cx, &view.input, "(|");
    }

    #[gpui::test]
    fn test_skip_records_no_history(cx: &mut TestAppContext) {
        let view = InputView::<EditorMode>::new(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        setup_cursors(&mut cx, &view.input, "(a|)");
        cx.update(|window, cx| {
            view.input.update(cx, |state, cx| {
                // Type a normal char (recorded), then skip over `)`.
                state.replace_text_in_range(None, "b", window, cx);
            });
        });
        assert_cursors(&mut cx, &view.input, "(ab|)");
        cx.update(|window, cx| {
            view.input.update(cx, |state, cx| {
                state.replace_text_in_range(None, ")", window, cx);
            });
        });
        // Skip is a pure cursor move: no history entry of its own.
        assert_cursors(&mut cx, &view.input, "(ab)|");
        // Undo removes `b`, never exposing a transient `())`.
        cx.update(|window, cx| {
            view.input
                .update(cx, |state, cx| state.undo(&Undo, window, cx));
        });
        assert_cursors(&mut cx, &view.input, "(a|)");
    }

    #[gpui::test]
    fn test_pair_insert_undo_removes_both(cx: &mut TestAppContext) {
        let view = InputView::<EditorMode>::new(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        setup_cursors(&mut cx, &view.input, "|");
        cx.update(|window, cx| {
            view.input.update(cx, |state, cx| {
                state.replace_text_in_range(None, "(", window, cx);
            });
        });
        assert_cursors(&mut cx, &view.input, "(|)");
        // One undo removes the whole pair (typing coalescing).
        cx.update(|window, cx| {
            view.input
                .update(cx, |state, cx| state.undo(&Undo, window, cx));
        });
        assert_cursors(&mut cx, &view.input, "|");
    }

    #[gpui::test]
    fn test_escaped_quote_does_not_skip(cx: &mut TestAppContext) {
        let view = InputView::<EditorMode>::new(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        // Odd backslashes: the typed quote is escaped, insert literally.
        setup_cursors(&mut cx, &view.input, "\"hello\\|\"");
        cx.update(|window, cx| {
            view.input.update(cx, |state, cx| {
                state.replace_text_in_range(None, "\"", window, cx);
            });
        });
        assert_cursors(&mut cx, &view.input, "\"hello\\\"|\"");
    }

    #[gpui::test]
    fn test_even_backslashes_still_skip(cx: &mut TestAppContext) {
        let view = InputView::<EditorMode>::new(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        // Even backslashes: quote is not escaped, skip over the terminator.
        setup_cursors(&mut cx, &view.input, "\"hello\\\\|\"");
        cx.update(|window, cx| {
            view.input.update(cx, |state, cx| {
                state.replace_text_in_range(None, "\"", window, cx);
            });
        });
        assert_cursors(&mut cx, &view.input, "\"hello\\\\\"|");
    }

    #[gpui::test]
    fn test_editor_options_survive_configuration_replacement(cx: &mut TestAppContext) {
        use crate::input::{BracketPair, LanguageConfig};

        let view = InputView::<EditorMode>::new(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        cx.update(|window, cx| {
            view.input.update(cx, |state, cx| {
                // Language changes update rules without changing editor preferences.
                state.set_smart_indent(false, window, cx);
                crate::input::set_language_config(
                    state.language_name(),
                    LanguageConfig::default().brackets([BracketPair::new("«", "»")]),
                    cx,
                );
            });
        });
        view.input.read_with(&cx, |state, _| {
            assert!(!state.mode.is_smart_indent(), "editor option preserved");
            assert!(state.mode.is_auto_close());
            let pairs = &state.mode.language_config().unwrap().brackets;
            assert_eq!(pairs.len(), 1, "pairs follow configuration");
            assert_eq!(pairs[0].open.as_ref(), "«");
        });
    }

    struct CommentAllProvider;
    impl crate::input::SyntaxContextProvider for CommentAllProvider {
        fn context_at(&self, _text: &ropey::Rope, _offset: usize) -> crate::input::SyntaxContext {
            crate::input::SyntaxContext::Comment
        }
    }

    struct StringAllProvider;
    impl crate::input::SyntaxContextProvider for StringAllProvider {
        fn context_at(&self, _text: &ropey::Rope, _offset: usize) -> crate::input::SyntaxContext {
            crate::input::SyntaxContext::String
        }
    }

    #[gpui::test]
    fn test_smart_indent_suppressed_in_strings(cx: &mut TestAppContext) {
        use std::rc::Rc;

        let view = InputView::<EditorMode>::new(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        cx.update(|_window, cx| {
            set_test_syntax_provider(Rc::new(StringAllProvider), cx);
        });
        // Trigger `{` inside a string: no extra level, base indent only.
        setup_cursors(&mut cx, &view.input, "  x = {|");
        cx.update(|window, cx| {
            view.input.update(cx, |state, cx| {
                state.enter(
                    &Enter {
                        secondary: false,
                        shift: false,
                    },
                    window,
                    cx,
                );
            });
        });
        assert_cursors(&mut cx, &view.input, "  x = {\n  |");
    }

    #[gpui::test]
    fn test_split_suppressed_in_strings(cx: &mut TestAppContext) {
        use std::rc::Rc;

        let view = InputView::<EditorMode>::new(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        cx.update(|_window, cx| {
            set_test_syntax_provider(Rc::new(StringAllProvider), cx);
        });
        // No three-way split inside strings: plain newline instead.
        setup_cursors(&mut cx, &view.input, "{|}");
        cx.update(|window, cx| {
            view.input.update(cx, |state, cx| {
                state.enter(
                    &Enter {
                        secondary: false,
                        shift: false,
                    },
                    window,
                    cx,
                );
            });
        });
        assert_cursors(&mut cx, &view.input, "{\n|}");
    }

    #[gpui::test]
    fn test_comment_context_disables_pairing(cx: &mut TestAppContext) {
        use std::rc::Rc;

        let view = InputView::<EditorMode>::new(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        cx.update(|_window, cx| {
            set_test_syntax_provider(Rc::new(CommentAllProvider), cx);
        });
        setup_cursors(&mut cx, &view.input, "|");
        cx.update(|window, cx| {
            view.input.update(cx, |state, cx| {
                state.replace_text_in_range(None, "(", window, cx);
            });
        });
        // In comments every character is literal.
        assert_cursors(&mut cx, &view.input, "(|");
    }

    #[gpui::test]
    fn test_backspace_deletes_empty_pair(cx: &mut TestAppContext) {
        let view = InputView::<EditorMode>::new(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        setup_cursors(&mut cx, &view.input, "{|}");
        cx.update(|window, cx| {
            view.input
                .update(cx, |state, cx| state.backspace(&Backspace, window, cx));
        });
        assert_cursors(&mut cx, &view.input, "|");
    }

    #[gpui::test]
    fn test_backspace_keeps_closer_with_content(cx: &mut TestAppContext) {
        let view = InputView::<EditorMode>::new(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        setup_cursors(&mut cx, &view.input, "{d|}");
        cx.update(|window, cx| {
            view.input
                .update(cx, |state, cx| state.backspace(&Backspace, window, cx));
        });
        // Only `d` is deleted, the closing brace stays.
        assert_cursors(&mut cx, &view.input, "{|}");
    }

    #[gpui::test]
    fn test_enter_splits_brackets(cx: &mut TestAppContext) {
        let view = InputView::<EditorMode>::new(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        setup_cursors(&mut cx, &view.input, "{|}");
        cx.update(|window, cx| {
            view.input.update(cx, |state, cx| {
                state.enter(
                    &Enter {
                        secondary: false,
                        shift: false,
                    },
                    window,
                    cx,
                );
            });
        });
        assert_cursors(&mut cx, &view.input, "{\n  |\n}");
        // Selection must be collapsed: typing next must insert, not replace.
        view.input.read_with(&cx, |state, _| {
            assert!(state.active_selection().is_empty());
        });
        cx.update(|window, cx| {
            view.input.update(cx, |state, cx| {
                state.replace_text_in_range(None, "x", window, cx);
            });
        });
        assert_cursors(&mut cx, &view.input, "{\n  x|\n}");
    }

    #[gpui::test]
    fn test_enter_smart_indent_after_brace(cx: &mut TestAppContext) {
        let view = InputView::<EditorMode>::new(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        setup_cursors(&mut cx, &view.input, "fn main() {|");
        cx.update(|window, cx| {
            view.input.update(cx, |state, cx| {
                // Without Insert pair '}' (see test_insert_pair_brace_on_enter).
                state.set_insert_pair_brace(false);
                state.enter(
                    &Enter {
                        secondary: false,
                        shift: false,
                    },
                    window,
                    cx,
                );
            });
        });
        assert_cursors(&mut cx, &view.input, "fn main() {\n  |");
    }

    /// Junction: Enter in `<a>|</a>` puts the end tag on its own line, as
    /// IntelliJ's EnterBetweenXmlTagsHandler.
    #[gpui::test]
    fn test_enter_between_xml_tags(cx: &mut TestAppContext) {
        let view = InputView::<EditorMode>::new(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        let enter = Enter { secondary: false, shift: false };
        setup_cursors(&mut cx, &view.input, "  <a x=\"1\">|</a>");
        cx.update(|window, cx| {
            view.input.update(cx, |state, cx| {
                crate::input::set_language_config(
                    state.language_name(),
                    LanguageConfig::default().indentation_rules(crate::input::IndentationRules::markup(false)),
                    cx,
                );
                state.enter(&enter, window, cx);
            });
        });
        assert_cursors(&mut cx, &view.input, "  <a x=\"1\">\n    |\n  </a>");
        // Not after text.
        setup_cursors(&mut cx, &view.input, "<a>t|</a>");
        cx.update(|window, cx| view.input.update(cx, |state, cx| state.enter(&enter, window, cx)));
        assert_cursors(&mut cx, &view.input, "<a>t\n|</a>");
    }

    #[gpui::test]
    fn test_start_new_line_enters_at_line_end(cx: &mut TestAppContext) {
        let view = InputView::<EditorMode>::new(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        setup_cursors(&mut cx, &view.input, "  fo|o {\n  }");
        cx.update(|window, cx| {
            view.input.update(cx, |state, cx| {
                crate::input::set_language_config(state.language_name(), LanguageConfig::default(), cx);
                state.start_new_line(window, cx);
                assert_eq!(state.value(), "  foo {\n    \n  }\n");
                assert_eq!(state.selection_ranges(), vec![12..12]);
            });
        });
        // Carets on one line make one new line; the active caret stays first.
        setup_cursors(&mut cx, &view.input, "a|b|\nc|");
        cx.update(|window, cx| {
            view.input.update(cx, |state, cx| {
                state.start_new_line(window, cx);
                assert_eq!(state.value(), "ab\n\nc\n\n");
                assert_eq!(state.selection_ranges(), vec![3..3, 6..6]);
            });
        });
    }

    #[gpui::test]
    fn test_start_new_line_before_current(cx: &mut TestAppContext) {
        let view = InputView::<EditorMode>::new(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        setup_cursors(&mut cx, &view.input, "fun a() {\n    x()\n}|");
        cx.update(|window, cx| {
            view.input.update(cx, |state, cx| {
                crate::input::set_language_config(state.language_name(), LanguageConfig::default(), cx);
                state.start_new_line_before(window, cx);
                assert_eq!(state.value(), "fun a() {\n    x()\n    \n}\n");
                assert_eq!(state.selection_ranges(), vec![22..22]);
                state.undo(&Undo, window, cx);
                assert_eq!(state.value(), "fun a() {\n    x()\n}\n");
            });
        });
        // On the first line; carets on one line make one new line.
        setup_cursors(&mut cx, &view.input, "a|b|\nc|");
        cx.update(|window, cx| {
            view.input.update(cx, |state, cx| {
                state.start_new_line_before(window, cx);
                assert_eq!(state.value(), "\nab\n\nc\n");
                assert_eq!(state.selection_ranges(), vec![0..0, 4..4]);
            });
        });
    }

    #[gpui::test]
    fn test_split_line_keeps_the_caret(cx: &mut TestAppContext) {
        let view = InputView::<EditorMode>::new(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        setup_cursors(&mut cx, &view.input, "  foo(|bar)");
        cx.update(|window, cx| {
            view.input.update(cx, |state, cx| {
                crate::input::set_language_config(state.language_name(), LanguageConfig::default(), cx);
                state.split_line(window, cx);
                assert_eq!(state.value(), "  foo(\n    bar)\n");
                assert_eq!(state.selection_ranges(), vec![6..6]);
            });
        });
        // Only whitespace before the caret: the indent goes on a new line above.
        setup_cursors(&mut cx, &view.input, "x\n  |y");
        cx.update(|window, cx| {
            view.input.update(cx, |state, cx| {
                state.split_line(window, cx);
                assert_eq!(state.value(), "x\n  \n  y\n");
                assert_eq!(state.selection_ranges(), vec![4..4]);
            });
        });
        // Several carets.
        setup_cursors(&mut cx, &view.input, "a|b\nc|d");
        cx.update(|window, cx| {
            view.input.update(cx, |state, cx| {
                state.split_line(window, cx);
                assert_eq!(state.value(), "a\nb\nc\nd\n");
                assert_eq!(state.selection_ranges(), vec![1..1, 5..5]);
            });
        });
    }

    #[gpui::test]
    fn test_enter_in_start_tag_spanning_lines(cx: &mut TestAppContext) {
        let view = InputView::<EditorMode>::new(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        let enter = Enter { secondary: false, shift: false };
        cx.update(|_, cx| {
            view.input.update(cx, |state, cx| {
                crate::input::set_language_config(
                    state.language_name(),
                    LanguageConfig::default().indentation_rules(crate::input::IndentationRules::markup(false)),
                    cx,
                );
            });
        });
        for (before, after) in [
            // Attributes continue one level deeper than the tag.
            ("<a|", "<a\n  |"),
            ("<a\n  x=\"1\"|", "<a\n  x=\"1\"\n  |"),
            ("<a x=\"b>c\"|", "<a x=\"b>c\"\n  |"),
            // The content goes one level deeper than the tag, not the attributes.
            ("  <a\n      x=\"1\">|", "  <a\n      x=\"1\">\n    |"),
            // The end tag right after it goes back to the tag's indent.
            ("  <a\n      x=\"1\">|</a>", "  <a\n      x=\"1\">\n    |\n  </a>"),
            // A self-closing tag's sibling lines up with the tag.
            ("  <a\n    x=\"1\" />|", "  <a\n    x=\"1\" />\n  |"),
        ] {
            setup_cursors(&mut cx, &view.input, before);
            cx.update(|window, cx| view.input.update(cx, |state, cx| state.enter(&enter, window, cx)));
            assert_cursors(&mut cx, &view.input, after);
        }
    }

    #[gpui::test]
    fn test_block_indent_tracks_all_preceding_edits(cx: &mut TestAppContext) {
        let view = multi_line(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        setup_cursors(&mut cx, &view.input, "|ab\n|cd\n|ef");
        cx.update(|window, cx| {
            view.input
                .update(cx, |state, cx| state.indent(true, window, cx));
        });
        assert_cursors(&mut cx, &view.input, "  |ab\n  |cd\n  |ef");
        cx.update(|window, cx| {
            view.input
                .update(cx, |state, cx| state.outdent(true, window, cx));
        });
        assert_cursors(&mut cx, &view.input, "|ab\n|cd\n|ef");
    }

    #[gpui::test]
    fn test_block_outdent_clamps_cursor_inside_indent(cx: &mut TestAppContext) {
        let view = multi_line(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        setup_cursors(&mut cx, &view.input, "ab\n | cd");
        cx.update(|window, cx| {
            view.input
                .update(cx, |state, cx| state.outdent(true, window, cx));
        });
        assert_cursors(&mut cx, &view.input, "ab\n|cd");
    }

    #[gpui::test]
    fn test_ime_restores_original_selection(cx: &mut TestAppContext) {
        let view = InputView::build(cx, |state| state);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        cx.update(|window, cx| {
            view.input.update(cx, |state, cx| {
                state.set_value("abc", window, cx);
                state.set_selected_range(1..2, cx);
                state.replace_and_mark_text_in_range(None, "ni", None, window, cx);
                state.replace_text_in_range(None, "你", window, cx);
                state.undo(&Undo, window, cx);
                assert_eq!(state.value(), "abc");
                assert_eq!(state.selected_range(), 1..2);
                state.redo(&Redo, window, cx);
                assert_eq!(state.selected_range(), 4..4);
            });
        });
    }

    #[gpui::test]
    fn test_noop_does_not_change_redo_selection(cx: &mut TestAppContext) {
        let view = multi_line(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        cx.update(|window, cx| {
            view.input.update(cx, |state, cx| {
                state.set_value("abc", window, cx);
                state.set_selected_range(1..1, cx);
                state.replace_text_in_range(None, "X", window, cx);
                state.set_selected_range(0..0, cx);
                state.replace_text_in_range(None, "", window, cx);
                state.undo(&Undo, window, cx);
                state.redo(&Redo, window, cx);
                assert_eq!(state.value(), "aXbc");
                assert_eq!(state.selected_range(), 2..2);
            });
        });
    }

    #[gpui::test]
    fn test_multi_cursor_insert_text(cx: &mut TestAppContext) {
        let view = multi_line(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        let input = view.input;

        setup_cursors(&mut cx, &input, "|hello |world|");
        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.replace_text_in_range(None, ">>>", window, cx);
            });
        });
        assert_cursors(&mut cx, &input, ">>>|hello >>>|world>>>|");
    }

    #[gpui::test]
    fn test_multi_cursor_delete_backward(cx: &mut TestAppContext) {
        let view = multi_line(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        let input = view.input;

        setup_cursors(&mut cx, &input, "|islands| cars|");
        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.backspace(&Backspace, window, cx);
            });
        });
        // The first cursor has nothing to delete. The others delete an `s`.
        assert_cursors(&mut cx, &input, "|island| car|");
    }

    #[gpui::test]
    fn test_multi_cursor_delete_forward_merges(cx: &mut TestAppContext) {
        let view = multi_line(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        let input = view.input;

        setup_cursors(&mut cx, &input, "hello| |world");
        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.delete(&Delete, window, cx);
            });
        });
        // Adjacent deletions merge into a single cursor.
        assert_cursors(&mut cx, &input, "hello|orld");
    }

    #[gpui::test]
    fn test_multi_cursor_multiline_insert_and_delete(cx: &mut TestAppContext) {
        let view = multi_line(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        let input = view.input;

        setup_cursors(&mut cx, &input, "|1\n|2\n|3");
        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.replace_text_in_range(None, "a", window, cx);
            });
        });
        assert_cursors(&mut cx, &input, "a|1\na|2\na|3");

        // The whole multi-edit insert is a single undo transaction.
        input.read_with(&cx, |state, _| {
            assert_eq!(state.undo_manager.undo_count(), 1);
        });

        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.backspace(&Backspace, window, cx);
            });
        });
        assert_cursors(&mut cx, &input, "|1\n|2\n|3");
    }

    #[gpui::test]
    fn test_add_cursor_below_preserves_column(cx: &mut TestAppContext) {
        let view = multi_line(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        let input = view.input;

        setup_cursors(&mut cx, &input, "ab|cd\nabcd");
        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.add_cursor_below(&AddCursorBelow, window, cx);
            });
        });
        assert_cursors(&mut cx, &input, "ab|cd\nab|cd");
    }

    #[gpui::test]
    fn test_add_cursor_at_rejects_duplicates(cx: &mut TestAppContext) {
        let view = multi_line(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        let input = view.input;

        setup_cursors(&mut cx, &input, "he|llo");
        cx.update(|_, cx| {
            input.update(cx, |state, cx| {
                // Duplicate of the existing cursor is rejected.
                state.add_cursor_at(2, cx);
                assert_eq!(state.selections.len(), 1);
                // A distinct offset adds a cursor.
                state.add_cursor_at(4, cx);
                assert_eq!(state.selections.len(), 2);
            });
        });
    }

    #[gpui::test]
    fn test_multi_cursor_undo_redo_restores_selections(cx: &mut TestAppContext) {
        let view = multi_line(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        let input = view.input;

        setup_cursors(&mut cx, &input, "|1\n|2\n|3");
        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.replace_text_in_range(None, "a", window, cx);
            });
        });
        assert_cursors(&mut cx, &input, "a|1\na|2\na|3");

        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.undo(&Undo, window, cx);
            });
        });
        assert_cursors(&mut cx, &input, "|1\n|2\n|3");

        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.redo(&Redo, window, cx);
            });
        });
        assert_cursors(&mut cx, &input, "a|1\na|2\na|3");
    }

    #[gpui::test]
    fn test_multi_cursor_undo_redo_different_line_lengths(cx: &mut TestAppContext) {
        let view = multi_line(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        let input = view.input;

        setup_cursors(&mut cx, &input, "abc123|\nabc12345|\nabc1234567|");
        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.replace_text_in_range(None, "a", window, cx);
            });
        });
        assert_cursors(&mut cx, &input, "abc123a|\nabc12345a|\nabc1234567a|");

        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.undo(&Undo, window, cx);
            });
        });
        assert_cursors(&mut cx, &input, "abc123|\nabc12345|\nabc1234567|");

        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.redo(&Redo, window, cx);
            });
        });
        assert_cursors(&mut cx, &input, "abc123a|\nabc12345a|\nabc1234567a|");
    }

    #[gpui::test]
    fn test_multi_cursor_undo_multiple_inserts(cx: &mut TestAppContext) {
        let view = multi_line(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        let input = view.input;

        setup_cursors(&mut cx, &input, "|1\n|2\n|3");
        for ch in ['a', 'b', 'c'] {
            cx.update(|window, cx| {
                input.update(cx, |state, cx| {
                    state.replace_text_in_range(None, &ch.to_string(), window, cx);
                });
            });
        }
        assert_cursors(&mut cx, &input, "abc|1\nabc|2\nabc|3");

        // The repeated keystrokes form one typing gesture.
        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                assert_eq!(state.undo_manager.undo_count(), 1);
                state.undo(&Undo, window, cx);
            });
        });
        assert_cursors(&mut cx, &input, "|1\n|2\n|3");

        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.redo(&Redo, window, cx);
            });
        });
        assert_cursors(&mut cx, &input, "abc|1\nabc|2\nabc|3");
    }

    #[gpui::test]
    fn test_multi_cursor_backspace_run_is_one_undo(cx: &mut TestAppContext) {
        let view = multi_line(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        let input = view.input;

        setup_cursors(&mut cx, &input, "abc|1\nabc|2\nabc|3");
        for _ in 0..3 {
            cx.update(|window, cx| {
                input.update(cx, |state, cx| {
                    state.backspace(&Backspace, window, cx);
                });
            });
        }
        assert_cursors(&mut cx, &input, "|1\n|2\n|3");

        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                assert_eq!(state.undo_manager.undo_count(), 1);
                state.undo(&Undo, window, cx);
            });
        });
        assert_cursors(&mut cx, &input, "abc|1\nabc|2\nabc|3");
    }

    #[gpui::test]
    fn test_adding_a_cursor_splits_the_typing_gesture(cx: &mut TestAppContext) {
        let view = multi_line(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        let input = view.input;

        setup_cursors(&mut cx, &input, "|1\n2\n3");
        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.replace_text_in_range(None, "a", window, cx);
                state.add_cursor_below(&AddCursorBelow, window, cx);
                state.replace_text_in_range(None, "b", window, cx);
            });
        });
        assert_cursors(&mut cx, &input, "ab|1\n2b|\n3");

        // The keystroke after the cursor was added is its own undo entry.
        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.undo(&Undo, window, cx);
            });
        });
        assert_cursors(&mut cx, &input, "a|1\n2|\n3");
    }

    #[gpui::test]
    fn test_multi_cursor_indent_is_one_undo(cx: &mut TestAppContext) {
        let view = multi_line(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        let input = view.input;

        setup_cursors(&mut cx, &input, "|1\n|2\n|3");
        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.indent_inline(&IndentInline, window, cx);
                assert_eq!(state.undo_manager.undo_count(), 1);
                state.undo(&Undo, window, cx);
            });
        });
        assert_cursors(&mut cx, &input, "|1\n|2\n|3");
    }

    #[gpui::test]
    fn test_multi_cursor_indent_then_outdent_roundtrips(cx: &mut TestAppContext) {
        let view = multi_line(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        let input = view.input;

        // Cursors at line starts.
        setup_cursors(&mut cx, &input, "|1\n|2\n|3");
        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.indent(false, window, cx);
            });
        });
        assert_cursors(&mut cx, &input, "  |1\n  |2\n  |3");

        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.outdent(false, window, cx);
            });
        });
        assert_cursors(&mut cx, &input, "|1\n|2\n|3");
    }

    #[gpui::test]
    fn test_inline_outdent_only_removes_line_indentation(cx: &mut TestAppContext) {
        let view = multi_line(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        let input = view.input;

        // A mid-line indent lands at the cursor, and the outdent does not
        // take it back: it only ever removes leading line indentation.
        setup_cursors(&mut cx, &input, "1|2\n1|2");
        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.indent(false, window, cx);
            });
        });
        assert_cursors(&mut cx, &input, "1  |2\n1  |2");

        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.outdent(false, window, cx);
            });
        });
        assert_cursors(&mut cx, &input, "1  |2\n1  |2");

        // A line with leading indentation loses that, wherever the cursor is.
        setup_cursors(&mut cx, &input, "  1|2\n  1|2");
        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.outdent(false, window, cx);
            });
        });
        assert_cursors(&mut cx, &input, "1|2\n1|2");
    }

    #[gpui::test]
    fn test_readonly_multi_cursor_commands_leave_state_unchanged(cx: &mut TestAppContext) {
        let view = multi_line(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        let input = view.input;

        setup_cursors(&mut cx, &input, "a|b\nc|d");
        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                let before: Vec<_> = state.selections.iter().copied().collect();
                state.set_readonly(true, cx);
                state.backspace(&Backspace, window, cx);
                state.indent_inline(&IndentInline, window, cx);

                assert_eq!(state.value(), "ab\ncd\n");
                assert_eq!(state.selections.iter().copied().collect::<Vec<_>>(), before);
            });
        });
    }

    /// Junction: the typed hook runs at every caret, as IntelliJ's typed
    /// handlers do, and the whole keystroke is one undo.
    #[gpui::test]
    fn test_typed_hook_at_every_caret(cx: &mut TestAppContext) {
        let view = multi_line(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        let input = view.input;

        setup_cursors(&mut cx, &input, "<a|\n<b|\nc|");
        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                let active_id = state.active_selection().id;
                // `>` after a tag name closes it; elsewhere `>` is typed as is.
                let hook: TypedHook = std::rc::Rc::new(|text: &Rope, caret: usize, typed: &str| {
                    let before = text.slice(0..caret).to_string();
                    let name = before.rsplit_once('<').map(|(_, n)| n.to_owned())?;
                    (typed == ">" && !name.is_empty() && !name.contains('\n'))
                        .then(|| TypedEdit { before: 0, text: format!("></{name}>"), replaces: 0, caret: 1 })
                });
                state.set_typed_hook(Some(hook));
                state.replace_text_in_range(None, ">", window, cx);
                assert_eq!(state.value(), "<a></a>\n<b></b>\nc>\n");
                let carets: Vec<usize> = state.selections.iter().map(|sel| sel.start).collect();
                assert_eq!(carets, vec![3, 11, 18]);
                assert_eq!(state.active_selection().id, active_id);
                state.undo(&Undo, window, cx);
                assert_eq!(state.value(), "<a\n<b\nc\n");
            });
        });
    }

    #[gpui::test]
    fn test_typed_quote_surrounds_every_selection(cx: &mut TestAppContext) {
        let view = InputView::<EditorMode>::new(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        let input = view.input;
        setup_cursors(&mut cx, &input, "ab cd ef|");
        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                let mut first = CursorSelection::new(state.selections.generate_id(), 0, 2);
                first.reversed = true;
                let second = CursorSelection::new(state.selections.generate_id(), 3, 5);
                let mut all: Vec<_> = vec![first, second];
                all.extend(state.selections.iter().copied());
                state.selections.replace_all(all);
                let active = state.active_selection().id;
                state.replace_text_in_range(None, "\"", window, cx);
                assert_eq!(state.value(), "\"ab\" \"cd\" ef\"\n");
                let after: Vec<_> = state.selections.iter().map(|s| (s.start, s.end, s.reversed)).collect();
                assert_eq!(after, vec![(1, 3, true), (6, 8, false), (13, 13, false)]);
                assert_eq!(state.active_selection().id, active);
                // Another quote swaps the quotes at both selections.
                let (x, y) = (state.selections.generate_id(), state.selections.generate_id());
                state.selections.replace_all(vec![CursorSelection::new(x, 0, 4), CursorSelection::new(y, 5, 9)]);
                state.replace_text_in_range(None, "'", window, cx);
                assert_eq!(state.value(), "'ab' 'cd' ef\"\n");
                state.undo(&Undo, window, cx);
                assert_eq!(state.value(), "\"ab\" \"cd\" ef\"\n");
                // Without the setting the selections are replaced.
                state.set_surround_selection(false);
                let (x, y) = (state.selections.generate_id(), state.selections.generate_id());
                state.selections.replace_all(vec![CursorSelection::new(x, 1, 3), CursorSelection::new(y, 6, 8)]);
                state.replace_text_in_range(None, "(", window, cx);
                assert_eq!(state.value(), "\"(\" \"(\" ef\"\n");
            });
        });
    }

    #[gpui::test]
    fn test_multi_cursor_edit_preserves_the_active_cursor(cx: &mut TestAppContext) {
        let view = multi_line(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        let input = view.input;

        setup_cursors(&mut cx, &input, "x|\n|y");
        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                let mut selections: Vec<_> = state.selections.iter().copied().collect();
                selections.swap(0, 1);
                state.selections.replace_all(selections);
                let active_id = state.active_selection().id;
                state.replace_text_in_range(None, "!", window, cx);
                assert_eq!(state.active_selection().id, active_id);
            });
        });
    }

    #[gpui::test]
    fn test_block_indent_outdent_with_selection(cx: &mut TestAppContext) {
        let view = multi_line(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        let input = view.input;

        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.set_value("line1\nline2\nline3", window, cx);
                let id = state.selections.generate_id();
                state
                    .selections
                    .replace_all(vec![CursorSelection::new(id, 0, 17)]);
                cx.notify();
            });
        });

        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.indent(true, window, cx);
            });
        });
        input.read_with(&cx, |state, _| {
            assert_eq!(state.text.to_string(), "  line1\n  line2\n  line3");
        });

        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.outdent(true, window, cx);
            });
        });
        input.read_with(&cx, |state, _| {
            assert_eq!(state.text.to_string(), "line1\nline2\nline3");
        });
    }

    #[gpui::test]
    fn test_multi_cursor_word_movement(cx: &mut TestAppContext) {
        let view = multi_line(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        let input = view.input;

        setup_cursors(
            &mut cx,
            &input,
            "on|e two three\none t|wo three\non|e two three",
        );

        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.move_to_next_word(&MoveToNextWord, window, cx);
            });
        });
        assert_cursors(
            &mut cx,
            &input,
            "one| two three\none two| three\none| two three",
        );

        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.move_to_previous_word(&MoveToPreviousWord, window, cx);
            });
        });
        assert_cursors(
            &mut cx,
            &input,
            "|one two three\none |two three\n|one two three",
        );

        // Move to end/start of document collapses to a single cursor.
        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.move_to_end(&MoveToEnd, window, cx);
            });
        });
        input.read_with(&cx, |state, _| {
            let cursors: Vec<usize> = state.selections.iter().map(|s| s.cursor_offset()).collect();
            assert_eq!(cursors, vec![state.text.len()]);
        });

        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.move_to_start(&MoveToStart, window, cx);
            });
        });
        input.read_with(&cx, |state, _| {
            let cursors: Vec<usize> = state.selections.iter().map(|s| s.cursor_offset()).collect();
            assert_eq!(cursors, vec![0]);
        });
    }

    #[gpui::test]
    fn test_multi_cursor_selection_commands(cx: &mut TestAppContext) {
        let view = multi_line(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        let input = view.input;

        setup_cursors(
            &mut cx,
            &input,
            "on|e two three\none t|wo three\non|e two three",
        );
        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.select_to_start_of_line(&SelectToStartOfLine, window, cx);
            });
        });
        assert_cursors(
            &mut cx,
            &input,
            "|one two three\n|one two three\n|one two three",
        );

        // Select to document start collapses to the active cursor only.
        setup_cursors(
            &mut cx,
            &input,
            "on|e two three\none t|wo three\non|e two three",
        );
        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.select_to_start(&SelectToStart, window, cx);
            });
        });
        input.read_with(&cx, |state, _| {
            let cursors: Vec<usize> = state.selections.iter().map(|s| s.cursor_offset()).collect();
            assert_eq!(cursors, vec![0]);
        });
    }

    #[gpui::test]
    fn test_multi_cursor_replace_selection(cx: &mut TestAppContext) {
        let view = multi_line(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        let input = view.input;

        setup_cursors(&mut cx, &input, "|a\n|b\n|c");
        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.select_right(&SelectRight, window, cx);
            });
        });
        input.read_with(&cx, |state, _| {
            let ranges: Vec<_> = state.selections.iter().map(|s| (s.start, s.end)).collect();
            assert_eq!(ranges, vec![(0, 1), (2, 3), (4, 5)]);
        });

        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.replace_text_in_range(None, "x", window, cx);
            });
        });
        assert_cursors(&mut cx, &input, "x|\nx|\nx|");
    }

    #[gpui::test]
    fn test_multi_cursor_escape_collapses(cx: &mut TestAppContext) {
        let view = multi_line(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        let input = view.input;

        setup_cursors(&mut cx, &input, "|a\n|b\n|c");
        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.escape(&Escape, window, cx);
            });
        });
        input.read_with(&cx, |state, _| {
            assert_eq!(state.selections.len(), 1);
        });
    }

    #[gpui::test]
    fn test_build_columnar_selection(cx: &mut TestAppContext) {
        let view = multi_line(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        let input = view.input;

        setup_cursors(&mut cx, &input, "abcd\nabcd\nabcd");
        cx.update(|_, cx| {
            input.update(cx, |state, cx| {
                // From row 0 col 1 to row 2 col 3.
                state.build_columnar_selection(
                    ColumnarPoint::new(1, 0),
                    ColumnarPoint::new(13, 0),
                    cx,
                );
                let ranges: Vec<_> = state.selections.iter().map(|s| (s.start, s.end)).collect();
                assert_eq!(ranges, vec![(1, 3), (6, 8), (11, 13)]);
            });
        });
    }

    #[gpui::test]
    fn test_columnar_selection_keeps_width_over_short_rows(cx: &mut TestAppContext) {
        let view = multi_line(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        let input = view.input;

        setup_cursors(&mut cx, &input, "abcdef\nab\nabcdef");
        cx.update(|_, cx| {
            input.update(cx, |state, cx| {
                // Ends on the short row, 3 columns past its end: the block still spans
                // columns 1..5, and only that row is clipped to what it has.
                state.build_columnar_selection(
                    ColumnarPoint::new(1, 0),
                    ColumnarPoint::new(9, 3),
                    cx,
                );
                let ranges: Vec<_> = state.selections.iter().map(|s| (s.start, s.end)).collect();
                assert_eq!(ranges, vec![(1, 5), (8, 9)]);
            });
        });
    }

    #[gpui::test]
    fn test_overwrite_mode_replaces_the_characters_after_each_caret(cx: &mut TestAppContext) {
        let view = multi_line(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        let input = view.input;

        setup_cursors(&mut cx, &input, "|abc\nx|y\nk|");
        let typed = |cx: &mut VisualTestContext, text: &'static str| {
            cx.update(|window, cx| input.update(cx, |state, cx| state.replace_text_in_range(None, text, window, cx)));
        };
        cx.update(|_, cx| input.update(cx, |state, cx| state.toggle_overwrite(cx)));
        typed(&mut cx, "(");
        // Plain typing: no closer added; never past the line end.
        assert_cursors(&mut cx, &input, "(|bc\nx(|\nk(|");
        typed(&mut cx, "QQ");
        assert_cursors(&mut cx, &input, "(QQ|\nx(QQ|\nk(QQ|");
        // One undo for the run of keystrokes.
        cx.update(|window, cx| input.update(cx, |state, cx| state.undo(&Undo, window, cx)));
        assert_cursors(&mut cx, &input, "|abc\nx|y\nk|");
        // A selection is replaced as in Insert mode.
        setup_cursors(&mut cx, &input, "a|bcd");
        cx.update(|_, cx| input.update(cx, |state, cx| { state.set_selection(1, 3); cx.notify() }));
        typed(&mut cx, "Z");
        assert_cursors(&mut cx, &input, "aZ|d");
        cx.update(|_, cx| input.update(cx, |state, cx| state.toggle_overwrite(cx)));
        typed(&mut cx, "Y");
        assert_cursors(&mut cx, &input, "aZY|d");
    }

    #[gpui::test]
    fn test_multi_cursor_paste_distributes_lines(cx: &mut TestAppContext) {
        let view = multi_line(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        let input = view.input;

        setup_cursors(&mut cx, &input, "|1\n|2\n|3");
        cx.update(|_, cx| {
            cx.write_to_clipboard(ClipboardItem::new_string("x\ny\nz".to_string()));
        });
        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.paste(&Paste, window, cx);
            });
        });
        // One clipboard line per cursor.
        assert_cursors(&mut cx, &input, "x|1\ny|2\nz|3");
    }

    #[gpui::test]
    fn test_paste_plain_skips_the_paste_hook(cx: &mut TestAppContext) {
        let view = InputView::build_editor(cx, |state| state);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        let input = view.input;

        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                // A hook that marks every pasted range it is handed.
                state.set_paste_hook(Some(Rc::new(|_, pasted: Range<usize>| vec![(pasted.start..pasted.start, "#".into())])));
                cx.write_to_clipboard(ClipboardItem::new_string("a\n  b".to_string()));

                state.paste(&Paste, window, cx);
                assert_eq!(state.value(), "#a\n  b");

                state.set_value("", window, cx);
                state.paste_plain(window, cx);
                assert_eq!(state.value(), "a\n  b");
                assert_eq!(state.cursor(), 5);
            });
        });
    }

    #[gpui::test]
    fn test_paste_without_text_leaves_the_selection_alone(cx: &mut TestAppContext) {
        use gpui::{ClipboardEntry, Image, ImageFormat};

        let input_view = InputView::build(cx, |state| state);
        let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
        let input = input_view.input;

        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.set_value("hello world", window, cx);
                state.select_all(window, cx);
                cx.write_to_clipboard(ClipboardItem {
                    entries: vec![ClipboardEntry::Image(Image::from_bytes(
                        ImageFormat::Png,
                        vec![0x89, b'P', b'N', b'G'],
                    ))],
                });

                // An image-only clipboard must not replace the selection
                // with nothing.
                state.paste(&Paste, window, cx);
                assert_eq!(state.value(), "hello world");
                assert_eq!(state.selected_range(), 0..11);
            });
        });
    }

    #[gpui::test]
    fn test_paste_target_tracks_edits_and_selections(cx: &mut TestAppContext) {
        let view = multi_line(cx);
        let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
        let input = view.input;

        setup_cursors(&mut cx, &input, "ab|c");
        let target = input.read_with(&cx, |state, _| state.paste_target());
        // Nothing happened: a paste asked for then still applies.
        assert_eq!(
            input.read_with(&cx, |state, _| state.paste_target()),
            target
        );

        // Moving the caret changes where the paste would go.
        cx.update(|_, cx| {
            input.update(cx, |state, cx| {
                let id = state.selections.generate_id();
                state
                    .selections
                    .replace_all(vec![CursorSelection::new(id, 1, 1)]);
                cx.notify();
            });
        });
        let moved = input.read_with(&cx, |state, _| state.paste_target());
        assert_ne!(moved, target);

        // Editing the text changes it too, even with the caret put back.
        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.replace_text_in_range_silent(None, "x", window, cx);
                let id = state.selections.generate_id();
                state
                    .selections
                    .replace_all(vec![CursorSelection::new(id, 1, 1)]);
            });
        });
        assert_ne!(input.read_with(&cx, |state, _| state.paste_target()), moved);
    }

    #[gpui::test]
    fn test_ime_candidate_bounds_fallback_before_repaint(cx: &mut TestAppContext) {
        let input_view = InputView::build_textarea(cx, |state| {
            state.default_value("这是一段已经输入的中文文字")
        });
        let mut visual = VisualTestContext::from_window(input_view.window_handle.into(), cx);
        visual.update(|window, cx| window.draw(cx).clear(cx));

        visual.update(|window, cx| {
            input_view.input.update(cx, |state, cx| {
                state.focus(window, cx);
                let len = state.text.len();
                state.set_cursor_to(len);
            });
        });
        visual.update(|window, cx| window.draw(cx).clear(cx));

        visual.update(|window, cx| {
            input_view.input.update(cx, |state, cx| {
                let bounds = state.text_bounds().unwrap_or_default();
                let before = state.selected_text_range(false, window, cx).unwrap().range;
                let previous = state
                    .bounds_for_range(before.end..before.end, bounds, window, cx)
                    .unwrap();

                state.replace_and_mark_text_in_range(None, "n", None, window, cx);

                let after = state.selected_text_range(false, window, cx).unwrap().range;
                let pending = state
                    .bounds_for_range(after.end..after.end, bounds, window, cx)
                    .unwrap();

                assert!(
                    (pending.origin.x - previous.origin.x).abs() < px(40.0),
                    "pending origin.x {:?} must remain close to previous origin.x {:?}",
                    pending.origin.x,
                    previous.origin.x
                );

                let range_bounds = state
                    .bounds_for_range(before.end..after.end, bounds, window, cx)
                    .unwrap();
                assert!(
                    (range_bounds.origin.x - previous.origin.x).abs() < px(40.0),
                    "range_bounds origin.x {:?} must remain close to previous origin.x {:?}",
                    range_bounds.origin.x,
                    previous.origin.x
                );
                assert!(range_bounds.size.width >= px(0.0));
            });
        });
    }
}

/// Methods that only a single-line input offers.
impl InputBaseState<crate::input::InputMode> {
    /// Create a single-line text input state.
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::new_in_mode(window, cx)
    }

    /// Set a custom step function of the [`super::NumberInput`].
    ///
    /// The `f` receives the current value and the [`StepAction`], and returns
    /// the step to apply, so the step can vary with the value.
    ///
    /// # Example
    ///
    /// ```ignore
    /// // At the boundary 1.0 the step is 0.1 going down and 0.5 going up.
    /// InputState::new(window, cx).step_by(|value, action, _cx| match action {
    ///     StepAction::Increment => if value < 1.0 { 0.1 } else { 0.5 },
    ///     StepAction::Decrement => if value <= 1.0 { 0.1 } else { 0.5 },
    /// })
    /// ```
    pub fn step_by(mut self, f: impl Fn(f64, StepAction, &mut App) -> f64 + 'static) -> Self {
        self.number_step = Some(NumberStep::by_value(f));
        self
    }

    /// Set with password masked state.
    pub fn masked(mut self, masked: bool) -> Self {
        self.masked = masked;
        self
    }

    /// Set the password masked state of the input field.
    pub fn set_masked(&mut self, masked: bool, _: &mut Window, cx: &mut Context<Self>) {
        self.masked = masked;
        cx.notify();
    }

    /// Set the regular expression pattern of the input field.
    pub fn pattern(mut self, pattern: regex::Regex) -> Self {
        self.pattern = Some(pattern);
        self
    }

    /// Set the regular expression pattern of the input field with reference.
    pub fn set_pattern(
        &mut self,
        pattern: regex::Regex,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) {
        self.pattern = Some(pattern);
    }

    /// Set the validation function of the input field.
    pub fn validate(mut self, f: impl Fn(&str, &mut App) -> bool + 'static) -> Self {
        self.validate = Some(Box::new(f));
        self
    }

    pub fn set_validator(
        &mut self,
        validate: impl Fn(&str, &mut App) -> bool + 'static,
        _cx: &mut Context<Self>,
    ) {
        self.validate = Some(Box::new(validate));
    }

    /// Set the step value of the [`super::NumberInput`] for increment/decrement.
    ///
    /// If any of `step`, `min`, `max` is set, the [`super::NumberInput`] will
    /// update the value internally (step by `step`, default 1, clamp to the
    /// `min`/`max` range and emit [`InputEvent::Change`]) instead of emitting
    /// [`super::NumberInputEvent::Step`].
    ///
    /// See also [`Self::step_by`] to calculate the step value
    /// based on the current value.
    pub fn step(mut self, step: impl Into<NumberStep>) -> Self {
        self.number_step = Some(step.into());
        self
    }

    /// Set the minimum value of the [`super::NumberInput`].
    ///
    /// The value will be clamped to the minimum value on stepping and on
    /// blur (only if the clamped value passes the `pattern`/`validate` check).
    /// See also [`Self::step`].
    pub fn min(mut self, min: f64) -> Self {
        self.number_min = Some(min);
        self
    }

    /// Set the maximum value of the [`super::NumberInput`].
    ///
    /// The value will be clamped to the maximum value on stepping and on
    /// blur (only if the clamped value passes the `pattern`/`validate` check).
    /// See also [`Self::step`].
    pub fn max(mut self, max: f64) -> Self {
        self.number_max = Some(max);
        self
    }

    /// Update the step value after construction, `None` to fall back to
    /// emitting [`super::NumberInputEvent::Step`] (if `min`, `max` are unset).
    ///
    /// See [`Self::step`] and [`Self::step_by`].
    pub fn set_step(
        &mut self,
        step: impl Into<Option<NumberStep>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) {
        self.number_step = step.into();
    }

    /// Update the minimum value after construction. See [`Self::min`].
    pub fn set_min(&mut self, min: Option<f64>, _: &mut Window, _: &mut Context<Self>) {
        self.number_min = min;
    }

    /// Update the maximum value after construction. See [`Self::max`].
    pub fn set_max(&mut self, max: Option<f64>, _: &mut Window, _: &mut Context<Self>) {
        self.number_max = max;
    }

    /// Set true to show spinner at the input right.
    pub fn set_loading(&mut self, loading: bool, _: &mut Window, cx: &mut Context<Self>) {
        self.loading = loading;
        cx.notify();
    }
}

/// Methods shared by the two multi-line modes, and reachable on neither a
/// single-line input nor anything else.
impl<M: crate::input::MultiLineMode> InputBaseState<M> {
    /// Whether the built-in search panel and its shortcut are enabled. Off by
    /// default, on for the code editor.
    ///
    /// This only concerns the panel. An input that is not searchable still
    /// answers [`InputBaseState::set_search_query`] and the other search
    /// methods, and lets `Ctrl-F` / `Cmd-F` bubble up to its ancestors, so an
    /// application can put its own search UI on top of the same engine.
    pub fn searchable(mut self, searchable: bool) -> Self {
        self.searchable = searchable;
        self
    }

    /// See [`InputBaseState::searchable`].
    pub fn set_searchable(&mut self, searchable: bool, cx: &mut Context<Self>) {
        self.searchable = searchable;
        cx.notify();
    }

    /// Set the soft wrap mode, default is true.
    #[doc(hidden)]
    pub fn soft_wrap(mut self, wrap: bool) -> Self {
        self.soft_wrap = wrap;
        self
    }

    /// Update the soft wrap mode, default is true.
    pub fn set_soft_wrap(&mut self, wrap: bool, _: &mut Window, cx: &mut Context<Self>) {
        self.soft_wrap = wrap;
        if wrap {
            let wrap_width = self
                .last_layout
                .as_ref()
                .and_then(|b| b.wrap_width)
                .unwrap_or(self.input_bounds.size.width);

            self.display_map.on_layout_changed(Some(wrap_width), cx);

            // Reset scroll to left 0
            let mut offset = self.scroll_handle.offset();
            offset.x = px(0.);
            self.scroll_handle.set_offset(offset);
        } else {
            self.display_map.on_layout_changed(None, cx);
        }
        cx.notify();
    }

    /// Set how soft-wrapped continuation lines are indented, default is [`WrappingIndent::Same`]
    #[doc(hidden)]
    pub fn wrapping_indent(mut self, wrapping_indent: WrappingIndent) -> Self {
        self.wrapping_indent = wrapping_indent;
        self
    }

    /// Update how soft-wrapped continuation lines are indented.
    pub fn set_wrapping_indent(
        &mut self,
        wrapping_indent: WrappingIndent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.wrapping_indent = wrapping_indent;
        self.display_map.set_wrapping_indent(wrapping_indent, cx);
        cx.notify();
    }
}

/// Methods that only ordinary multi-line text offers.
impl InputBaseState<crate::input::TextareaMode> {
    /// Create a multi-line text state.
    ///
    /// Being multi-line is carried by the mode, not by the layout, so the
    /// default plain-text layout needs no adjustment here.
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::new_in_mode(window, cx)
    }

    pub fn set_auto_grow(&mut self, min_rows: usize, max_rows: usize, cx: &mut Context<Self>) {
        self.mode = LayoutMode::auto_grow(min_rows, max_rows.max(min_rows));
        cx.notify();
    }

    /// Set the number of rows for the multi-line Textarea.
    ///
    /// This is only used when `multi_line` is set to true. The input is at least
    /// this many lines tall.
    ///
    /// default: 1
    #[doc(hidden)]
    pub fn rows(mut self, rows: usize) -> Self {
        match &mut self.mode {
            LayoutMode::PlainText { rows: r, .. } | LayoutMode::CodeEditor { rows: r, .. } => {
                *r = rows
            }
            LayoutMode::AutoGrow {
                max_rows: max_r,
                rows: r,
                ..
            } => {
                *r = rows;
                *max_r = rows;
            }
        }
        self
    }

    pub fn set_rows(&mut self, rows: usize, cx: &mut Context<Self>) {
        match &mut self.mode {
            LayoutMode::PlainText { rows: value, .. }
            | LayoutMode::CodeEditor { rows: value, .. } => *value = rows,
            LayoutMode::AutoGrow {
                rows: value,
                max_rows,
                ..
            } => {
                *value = rows;
                *max_rows = rows;
            }
        }
        cx.notify();
    }

    /// Grow with the content from `min_rows` through `max_rows`.
    pub fn auto_grow(mut self, min_rows: usize, max_rows: usize) -> Self {
        self.mode = LayoutMode::auto_grow(min_rows, max_rows);
        self
    }
}

/// Methods that only a source-code editor offers.
impl InputBaseState<crate::input::EditorMode> {
    /// Create a source-code editor state.
    ///
    /// Default options: line numbers on, tab size 2 with soft tabs, indent
    /// guides on, multi-line, and search enabled. Set the language for syntax
    /// highlighting with [`Self::language`]; without one the text is shown
    /// unhighlighted.
    ///
    /// The editor aims at simple code editing or display, not at being a
    /// full-featured code editor. It offers syntax highlighting, auto indent,
    /// line numbers, and handles large text up to about 50K lines.
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut state = Self::new_in_mode(window, cx);
        state.mode = LayoutMode::code_editor(super::EditorLanguage::new(cx));
        state.searchable = true;
        state
    }

    /// Set the language to highlight, e.g. `"rust"`.
    ///
    /// See [`Self::set_highlighter`] to change it after construction.
    pub fn language(mut self, language: impl Into<SharedString>) -> Self {
        if let LayoutMode::CodeEditor {
            language: l,
            highlighter,
            ..
        } = &mut self.mode
        {
            l.set_name(language.into());
            *highlighter.borrow_mut() = None;
        }
        self
    }

    /// The current language name, e.g. `"rust"`.
    pub fn language_name(&self) -> SharedString {
        match &self.mode {
            LayoutMode::CodeEditor { language, .. } => language.name(),
            _ => SharedString::default(),
        }
    }

    /// Set enable/disable code folding.
    ///
    /// Default: true
    #[doc(hidden)]
    pub fn folding(mut self, folding: bool) -> Self {
        if let LayoutMode::CodeEditor { folding: f, .. } = &mut self.mode {
            *f = folding;
        }
        self
    }

    /// Set code folding at runtime.
    ///
    /// When disabling, all existing folds are cleared.
    pub fn set_folding(&mut self, folding: bool, _: &mut Window, cx: &mut Context<Self>) {
        if let LayoutMode::CodeEditor { folding: f, .. } = &mut self.mode {
            *f = folding;
        }
        if !folding {
            self.display_map.clear_folds();
        }
        cx.notify();
    }

    /// Junction: IntelliJ's Collapse (Ctrl+-) / Expand (Ctrl+=): the
    /// innermost foldable range around `line` that isn't already in that
    /// state (Collapse again folds the next one out). Returns the start
    /// line of the one changed.
    pub fn fold_at_line(&mut self, line: usize, folded: bool, cx: &mut Context<Self>) -> Option<usize> {
        let target = self
            .display_map
            .fold_candidates()
            .iter()
            .filter(|f| f.start_line <= line && line <= f.end_line && self.display_map.is_folded_at(f.start_line) != folded)
            // Collapse: the innermost; Expand: the outermost folded one.
            .min_by_key(|f| if folded { f.end_line - f.start_line } else { usize::MAX - (f.end_line - f.start_line) })
            .map(|f| f.start_line);
        let start_line = target?;
        self.display_map.set_folded(start_line, folded);
        cx.notify();
        Some(start_line)
    }

    /// Junction: every selection's byte range (start <= end). The active one
    /// comes first, then the others from the newest to the oldest added by
    /// [`Self::add_selection_range`].
    pub fn selection_ranges(&self) -> Vec<Range<usize>> {
        self.selections.iter().map(|s| s.start..s.end).collect()
    }

    /// Junction: IntelliJ's Add Selection for Next Occurrence (Alt+J): the
    /// selections there stay, `range` is added as the active one and
    /// scrolled into view.
    pub fn add_selection_range(&mut self, range: Range<usize>, cx: &mut Context<Self>) {
        if !self.is_multi_line() {
            return;
        }
        let start = self.text.clip_offset(range.start, Bias::Left);
        let end = self.text.clip_offset(range.end, Bias::Right).max(start);
        self.undo_manager.break_transaction_coalescing();
        let id = self.selections.generate_id();
        let mut all: Vec<CursorSelection> = self.selections.iter().copied().collect();
        all.retain(|s| !(s.start == start && s.end == end));
        all.insert(0, CursorSelection::new(id, start, end));
        self.selections.replace_all(all);
        self.selected_word_range = None;
        self.scroll_to(end, None, cx);
        cx.notify();
    }

    /// Junction: IntelliJ's Unselect Occurrence (Shift+Alt+J): drops the
    /// active selection, and the one added before it becomes active. Does
    /// nothing when there is only one.
    pub fn remove_active_selection(&mut self, cx: &mut Context<Self>) {
        if self.selections.is_single() {
            return;
        }
        let rest: Vec<CursorSelection> = self.selections.iter().skip(1).copied().collect();
        let end = rest[0].end;
        self.selections.replace_all(rest);
        self.undo_manager.break_transaction_coalescing();
        self.scroll_to(end, None, cx);
        cx.notify();
    }

    /// Junction: replaces every selection (Select All Occurrences); the
    /// first range becomes the active one. An empty list does nothing.
    /// Junction: every selection with its caret (at either end, or inside
    /// after [`Self::set_selection_ranges_with_carets`]).
    pub fn selections_with_carets(&self) -> Vec<(Range<usize>, usize)> {
        self.selections.iter().map(|s| (s.start..s.end, s.cursor_offset())).collect()
    }

    /// Junction: [`Self::set_selection_ranges`] with each selection's caret
    /// left at the given offset, as IntelliJ's Extend Selection changes
    /// only each caret's selection. Selections that overlap merge, keeping
    /// the caret at the merged range's end.
    pub fn set_selection_ranges_with_carets(&mut self, ranges: Vec<(Range<usize>, usize)>, cx: &mut Context<Self>) {
        if ranges.is_empty() || ranges.len() > 1 && !self.is_multi_line() {
            return;
        }
        self.undo_manager.break_transaction_coalescing();
        let mut all = Vec::with_capacity(ranges.len());
        for (range, caret) in ranges {
            let start = self.text.clip_offset(range.start, Bias::Left);
            let end = self.text.clip_offset(range.end, Bias::Right).max(start);
            let id = self.selections.generate_id();
            let mut sel = CursorSelection::new(id, start, end);
            if start < end && caret == start {
                sel.reversed = true;
            } else if start < caret && caret < end {
                sel.inner_caret = Some((start, end, caret));
            }
            all.push(sel);
        }
        let caret = all[0].cursor_offset();
        self.selections.replace_all(all);
        self.selections.merge_overlapping();
        self.selected_word_range = None;
        self.scroll_to(caret, None, cx);
        cx.notify();
    }

    pub fn set_selection_ranges(&mut self, ranges: Vec<Range<usize>>, cx: &mut Context<Self>) {
        if ranges.is_empty() {
            return;
        }
        if ranges.len() > 1 && !self.is_multi_line() {
            return;
        }
        self.undo_manager.break_transaction_coalescing();
        let mut all = Vec::with_capacity(ranges.len());
        for range in ranges {
            let start = self.text.clip_offset(range.start, Bias::Left);
            let end = self.text.clip_offset(range.end, Bias::Right).max(start);
            let id = self.selections.generate_id();
            all.push(CursorSelection::new(id, start, end));
        }
        let end = all[0].end;
        self.selections.replace_all(all);
        self.selections.merge_overlapping();
        self.selected_word_range = None;
        self.scroll_to(end, None, cx);
        cx.notify();
    }

    /// Junction: every foldable range as its first and last line and
    /// whether it's folded, for Code › Folding's recursive and level actions.
    pub fn fold_regions(&self) -> Vec<(usize, usize, bool)> {
        self.display_map
            .fold_candidates()
            .iter()
            .map(|f| (f.start_line, f.end_line, self.display_map.is_folded_at(f.start_line)))
            .collect()
    }

    /// Junction: folds (true) or opens the ranges starting on these lines.
    pub fn set_folds(&mut self, folds: &[(usize, bool)], cx: &mut Context<Self>) {
        for &(start_line, folded) in folds {
            self.display_map.set_folded(start_line, folded);
        }
        cx.notify();
    }

    /// Junction: Collapse All (Ctrl+Shift+-) / Expand All (Ctrl+Shift+=).
    pub fn fold_all(&mut self, folded: bool, cx: &mut Context<Self>) {
        let starts: Vec<usize> = self.display_map.fold_candidates().iter().map(|f| f.start_line).collect();
        for start_line in starts {
            self.display_map.set_folded(start_line, folded);
        }
        cx.notify();
    }

    /// Unfold any folded ranges that hide the given position.
    ///
    /// Use this to reveal a position before acting on it (e.g. before
    /// [`Self::set_cursor_position`], which stops at a fold boundary),
    /// without touching folds elsewhere in the buffer. Fold candidates are
    /// kept, so the opened ranges can be folded again from the gutter.
    ///
    /// A fold keeps its own first and last line visible, so a position on
    /// either of them opens nothing (Junction: unless it collapses into a
    /// placeholder, which hides its last line and the rest of its first).
    /// Nested folds all open, since opening only the outermost would leave
    /// the position hidden.
    ///
    /// Returns whether any fold was opened.
    pub fn unfold_at(&mut self, position: impl Into<Position>, cx: &mut Context<Self>) -> bool {
        let offset = self.text.position_to_offset(&position.into());
        let line = self.text.offset_to_point(offset).row;
        // A fold hides start_line + 1 ..= end_line - 1, so a line is hidden
        // exactly when some folded range strictly contains it. Junction: a
        // fold collapsed into a placeholder hides the text the placeholder
        // stands for; what follows it on the last line stays in view.
        let covering: Vec<usize> = self
            .display_map
            .folded_ranges()
            .iter()
            .filter(|fold| match self.display_map.collapsed_fold_at(fold.start_line) {
                Some((fold, placeholder)) => {
                    let span = self.display_map.collapsed_span(&fold, &placeholder);
                    span.start < offset && offset < span.end
                }
                None => line > fold.start_line && line < fold.end_line,
            })
            .map(|fold| fold.start_line)
            .collect();
        if covering.is_empty() {
            return false;
        }

        for start_line in covering {
            self.display_map.set_folded(start_line, false);
        }
        cx.notify();
        true
    }

    /// Junction: the height of what the application draws over the top of
    /// the viewport (IntelliJ's sticky lines panel). Scrolls to the caret
    /// treat it as outside the view, as IntelliJ's
    /// `ScrollingModelImpl.stickyPanelAdjust`: a caret moved under it
    /// scrolls out, and navigation centers in the rest of the view.
    pub fn set_top_inset(&mut self, inset: Pixels) {
        self.top_inset = inset.max(px(0.));
    }

    /// Junction: opens every collapsed fold that touches a buffer line, as
    /// IntelliJ's navigation does (`OpenFileDescriptor.unfoldCurrentLine`:
    /// regions intersecting the line's range, ends included), so a
    /// declaration whose body is folded into `{...}` opens when navigated
    /// to. A fold with no placeholder keeps its first and last lines in
    /// view, so only a line inside it opens it.
    ///
    /// Returns whether any fold was opened.
    pub fn unfold_line(&mut self, line: usize, cx: &mut Context<Self>) -> bool {
        if line >= self.text.lines_len() {
            return false;
        }
        let (start, end) = (self.text.line_start_offset(line), self.text.line_end_offset(line));
        let touching: Vec<usize> = self
            .display_map
            .folded_ranges()
            .iter()
            .filter(|fold| match self.display_map.collapsed_fold_at(fold.start_line) {
                Some((fold, placeholder)) => {
                    let span = self.display_map.collapsed_span(&fold, &placeholder);
                    span.start <= end && start <= span.end
                }
                None => line > fold.start_line && line < fold.end_line,
            })
            .map(|fold| fold.start_line)
            .collect();
        if touching.is_empty() {
            return false;
        }
        for start_line in touching {
            self.display_map.set_folded(start_line, false);
        }
        cx.notify();
        true
    }

    /// Set enable/disable line number.
    #[doc(hidden)]
    pub fn line_number(mut self, line_number: bool) -> Self {
        if let LayoutMode::CodeEditor { line_number: l, .. } = &mut self.mode {
            *l = line_number;
        }
        self
    }

    /// Set line number.
    pub fn set_line_number(&mut self, line_number: bool, _: &mut Window, cx: &mut Context<Self>) {
        if let LayoutMode::CodeEditor { line_number: l, .. } = &mut self.mode {
            *l = line_number;
        }
        cx.notify();
    }

    /// Set enable/disable automatic closing brackets and quotes.
    ///
    /// When enabled, typing an opener from [`LanguageConfig::auto_closing_pairs`](crate::input::language_config::LanguageConfig::auto_closing_pairs) inserts the
    /// matching closer and places the cursor inside. Typing a closer that is
    /// already present just moves past it. Default: true
    #[doc(hidden)]
    pub fn auto_close(mut self, auto_close: bool) -> Self {
        self.mode.set_auto_close(auto_close);
        self
    }

    /// Set automatic closing brackets and quotes at runtime.
    pub fn set_auto_close(&mut self, auto_close: bool, _: &mut Window, cx: &mut Context<Self>) {
        self.mode.set_auto_close(auto_close);
        cx.notify();
    }

    /// Set enable/disable smart indent on Enter.
    ///
    /// When enabled, Enter uses structural brackets and
    /// [`LanguageConfig::indentation_rules`](crate::input::language_config::LanguageConfig::indentation_rules) to choose indentation.
    /// Default: true
    #[doc(hidden)]
    pub fn smart_indent(mut self, smart_indent: bool) -> Self {
        self.mode.set_smart_indent(smart_indent);
        self
    }

    /// Set smart indent on Enter at runtime.
    pub fn set_smart_indent(&mut self, smart_indent: bool, _: &mut Window, cx: &mut Context<Self>) {
        self.mode.set_smart_indent(smart_indent);
        cx.notify();
    }
}

/// Junction: whether Enter after `line` (its code, trimmed) goes on with
/// the statement it starts, so the new line takes a continuation indent
/// as IntelliJ's Java and Kotlin formatters give it: after a binary
/// operator, `=`, `.`, an opening parenthesis or bracket, or a comma in
/// parentheses opened on the line. Not when `above` already left the
/// statement going (the line is a continuation itself) or the line is
/// one.
fn continues_statement(line: &str, above: Option<&str>) -> bool {
    let open = bracket_balance(line);
    let leading = ['.', '+', '-', '*', '/', '%', '&', '|', '^', '?', ':'];
    if line.starts_with(leading) && !line.starts_with("--") && !line.starts_with("++") || open < 0 {
        return false;
    }
    goes_on(line, open > 0) && !above.is_some_and(|a| goes_on(a, true))
}

/// Junction: whether `line` ends with an operator of a binary expression:
/// logic, a comparison, arithmetic, or an infix call (`a to`).
fn ends_with_binary(line: &str) -> bool {
    if ["&&", "||", "==", "!=", "<=", ">=", " <", " >", " +", " -", " *", " /", " %"].iter().any(|op| line.ends_with(op)) {
        return true;
    }
    let Some((before, word)) = line.rsplit_once(' ') else { return false };
    let before = before.trim_end();
    // An operand before it, not `return to` or `val then`.
    let previous = before.rsplit(|c: char| !c.is_alphanumeric() && c != '_').next().unwrap_or("");
    ["to", "then", "and", "or", "xor", "shl", "shr", "ushr", "until", "downTo", "provides"].contains(&word)
        && before.ends_with(|c: char| c.is_alphanumeric() || matches!(c, '_' | ')' | ']' | '}' | '"'))
        && !["return", "throw", "else", "val", "var", "fun", "class", "object", "by", "in"].contains(&previous)
}

/// Junction: whether `line` leaves a block open for the lines below: ending
/// with `{`, or with the arrow of a lambda's parameters (`map { name ->`).
fn opens_block(line: &str) -> bool {
    let line = line.trim_end();
    line.ends_with('{') || line.ends_with("->") && line.matches('{').count() > line.matches('}').count()
}

/// Junction: where the statement that `line` (trimmed) finishes started,
/// as an index into `above` (the lines above it with text, trimmed of
/// trailing space, nearest first), when it started on a line above: the
/// line opening the parentheses `line` closes, and up past lines that
/// left it going. Enter after it goes back to that line's indent, as
/// IntelliJ's formatter. Only for a line ending with `;` or `{`, or one
/// closing parentheses opened above; with `bare` statements (Kotlin's,
/// without `;`) also for a continuation line that leaves nothing open.
fn finished_statement_start(line: &str, above: &[String], bare: bool) -> Option<usize> {
    let mut open = bracket_balance(line);
    let ended = line.ends_with(';') || line.ends_with('{') || open < 0;
    let continued = line.starts_with('.') || line.starts_with("?.") || above.first().is_some_and(|a| goes_on(a.trim(), true));
    if !(ended || bare && continued) || continues_statement(line, None) && !line.ends_with('{') {
        return None;
    }
    let mut start = None;
    let mut next = 0;
    while open < 0 {
        let l = above.get(next)?.trim();
        open += bracket_balance(l);
        start = Some(next);
        next += 1;
    }
    // A block's body goes by the line opening its parentheses
    // (`if (a &&` / `b) {`), but by its own line in a call chain.
    if opens_block(line) {
        return start;
    }
    // Up past lines leaving it going, and above a call chain's `.next()`.
    let mut below = start.map_or(line, |i| above[i].trim());
    while let Some(l) = above.get(next) {
        let chained = below.starts_with('.') || below.starts_with("?.");
        if !chained && !goes_on(l.trim(), true) {
            break;
        }
        start = Some(next);
        below = l.trim();
        next += 1;
    }
    // `foo(a,` / `b` is still inside the call.
    if !ended && start.is_some_and(|i| above[..=i].iter().map(|l| bracket_balance(l.trim())).sum::<i32>() + open != 0) {
        return None;
    }
    start
}

/// Junction: where the first parameter after a declaration's still open
/// `(` starts on `line` (ending with `,`), as a byte offset into it.
/// With `calls`, a call's argument too; the flag says whether it is a
/// declaration's.
fn parameter_column(line: &str, calls: bool) -> Option<(usize, bool)> {
    let code = line.trim_start();
    let declaration = declares(code);
    if !code.ends_with(',') || !(declaration || calls) {
        return None;
    }
    // The last `(` the line leaves open, outside strings.
    let mut opens = Vec::new();
    let mut quote = None;
    let mut chars = line.char_indices();
    while let Some((i, c)) = chars.next() {
        match (quote, c) {
            (Some(_), '\\') => {
                chars.next();
            }
            (Some(q), c) if c == q => quote = None,
            (None, '"' | '\'') => quote = Some(c),
            (None, '(') => opens.push(i),
            (None, ')') => {
                opens.pop();
            }
            _ => {}
        }
    }
    let open = *opens.last()?;
    let after = &line[open + 1..];
    Some((open + 1 + after.len() - after.trim_start().len(), declaration))
}

/// Parentheses and brackets `line` leaves open (negative when it closes
/// more than it opens), outside strings.
fn bracket_balance(line: &str) -> i32 {
    let mut open = 0i32;
    let mut quote = None;
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        match (quote, c) {
            (Some(_), '\\') => {
                chars.next();
            }
            (Some(q), c) if c == q => quote = None,
            (None, '"' | '\'') => quote = Some(c),
            (None, '(' | '[') => open += 1,
            (None, ')' | ']') => open -= 1,
            _ => {}
        }
    }
    open
}

/// A method, function or constructor declaration: `fun`, or a type and a
/// name before the parameters (not a call or `new`).
fn declares(line: &str) -> bool {
    let head = line.split('(').next().unwrap_or("");
    let words: Vec<&str> = head.split_whitespace().filter(|w| !w.starts_with('@')).collect();
    words.contains(&"fun")
        || !head.contains(['=', '.']) && words.len() >= 2 && !["return", "new", "throw", "else", "case", "assert", "yield", "if", "while", "for", "switch", "catch", "synchronized"].contains(&words[0])
}

/// Whether `line` (trimmed) ends leaving its statement going: a binary
/// operator, `=`, `.`, `(` / `[`, or a comma (in parentheses, when
/// `open_parens`, and not a declaration's).
fn goes_on(line: &str, open_parens: bool) -> bool {
    if line.starts_with("import ") || line.starts_with("package ") || line.starts_with('@') && !line.contains('(') || line.starts_with("//") {
        return false;
    }
    let before = |op: &str| line[..line.len() - op.len()].chars().next_back();
    if line.ends_with("?:") || ends_with_binary(line) {
        return true;
    }
    if line.ends_with("++") || line.ends_with("--") || line.ends_with("->") || line.ends_with("::") {
        return false;
    }
    match line.chars().next_back() {
        Some('(' | '[') => true,
        // Parameters of a declaration line up with the first one
        // (ALIGN_MULTILINE_PARAMETERS); arguments take the continuation.
        Some(',') => open_parens && !declares(line),
        Some('=') => !matches!(before("="), Some('=' | '!' | '<' | '>')),
        // `String?` and `Array<*>` are types, `a.*` an import.
        Some('?') => before("?").is_some_and(char::is_whitespace),
        Some('+' | '-' | '*' | '/' | '%' | '&' | '|' | '^') => !matches!(before("+"), Some('.' | '(' | '<')),
        Some('.') => !line.ends_with(".."),
        _ => false,
    }
}

/// Junction: the tags a Javadoc stub gets for the declaration `code` starts
/// with, as IntelliJ's `JavaDocumentationProvider.generateDocumentationContentStub`:
/// `@param` for each parameter and type parameter of a method, `@return` when
/// it returns something, `@throws` for each exception it declares, and for a
/// class its type parameters (and a record's components).
fn java_doc_stub(code: &str) -> Vec<String> {
    let ident = |c: char| c.is_alphanumeric() || c == '_' || c == '$';
    // Leading annotations, with their arguments.
    let mut s = code.trim_start();
    while let Some(after) = s.strip_prefix('@') {
        if after.starts_with("interface") {
            break;
        }
        let name = after.find(|c: char| !(ident(c) || c == '.')).unwrap_or(after.len());
        s = after[name..].trim_start();
        if s.starts_with('(') {
            let Some(close) = matching(s, 0) else { return Vec::new() };
            s = s[close + 1..].trim_start();
        }
    }
    // The header, up to its body, `;` or initializer.
    let mut depth = 0i32;
    let mut end = s.len();
    for (i, c) in s.char_indices() {
        match c {
            '(' | '<' | '[' => depth += 1,
            ')' | '>' | ']' => depth -= 1,
            '{' | ';' | '=' if depth <= 0 => {
                end = i;
                break;
            }
            _ => {}
        }
    }
    let header = &s[..end];
    let paren = top_level_paren(header);
    // The words before any `(`: a class keyword there must have a name after it.
    let words: Vec<&str> =
        header[..paren.unwrap_or(header.len())].split(|c: char| !ident(c)).filter(|w| !w.is_empty()).collect();
    let mut tags = Vec::new();
    let type_params = |list: &str, tags: &mut Vec<String>| {
        for param in split_top_level(list) {
            if let Some(name) = param.split(|c: char| !ident(c)).find(|w| !w.is_empty()) {
                tags.push(format!("@param <{name}>"));
            }
        }
    };
    let last_name = |param: &str| -> Option<String> {
        let param = param.trim().trim_end_matches(|c: char| c == '[' || c == ']' || c.is_whitespace());
        let name = param.rsplit(|c: char| !ident(c)).find(|w| !w.is_empty())?;
        name.starts_with(|c: char| !c.is_ascii_digit()).then(|| name.to_owned())
    };
    if let Some(kind) = words
        .iter()
        .position(|w| matches!(*w, "class" | "interface" | "enum" | "record"))
        .filter(|&kind| kind + 1 < words.len())
    {
        // A class: after its name, `<T, U>` and a record's `(int x, int y)`.
        let name = words[kind + 1];
        let keyword = header.find(words[kind]).unwrap_or(0);
        let Some(at) = header[keyword..].find(name).map(|at| keyword + at) else { return Vec::new() };
        let mut tail = header[at + name.len()..].trim_start();
        let mut generics = None;
        if tail.starts_with('<') {
            let Some(close) = matching(tail, 0) else { return Vec::new() };
            generics = Some(&tail[1..close]);
            tail = tail[close + 1..].trim_start();
        }
        if words[kind] == "record" && tail.starts_with('(') {
            let Some(close) = matching(tail, 0) else { return Vec::new() };
            for component in split_top_level(&tail[1..close]) {
                if let Some(name) = last_name(&strip_annotations(component)) {
                    tags.push(format!("@param {name}"));
                }
            }
        }
        if let Some(generics) = generics {
            type_params(generics, &mut tags);
        }
        return tags;
    }
    // A method: `modifiers <T> Type name(params) throws E`.
    let Some(open) = paren else { return Vec::new() };
    let Some(close) = matching(header, open) else { return Vec::new() };
    let prefix = header[..open].trim_end();
    let name_start = prefix.rfind(|c: char| !ident(c)).map_or(0, |i| i + 1);
    if name_start == prefix.len() {
        return Vec::new();
    }
    let mut lead = prefix[..name_start].trim();
    const MODIFIERS: &[&str] = &[
        "public", "protected", "private", "static", "final", "abstract", "synchronized", "native",
        "default", "strictfp",
    ];
    let mut generics = None;
    loop {
        if let Some(word) = MODIFIERS.iter().find(|m| lead.starts_with(**m) && !lead[m.len()..].starts_with(ident)) {
            lead = lead[word.len()..].trim_start();
        } else if lead.starts_with('<') && generics.is_none() {
            let Some(end) = matching(lead, 0) else { return Vec::new() };
            generics = Some(&lead[1..end]);
            lead = lead[end + 1..].trim_start();
        } else {
            break;
        }
    }
    for param in split_top_level(&header[open + 1..close]) {
        let param = strip_annotations(param);
        if param.trim().is_empty() {
            continue;
        }
        if let Some(name) = last_name(&param).filter(|n| n != "this") {
            tags.push(format!("@param {name}"));
        }
    }
    if let Some(generics) = generics {
        type_params(generics, &mut tags);
    }
    if !lead.is_empty() && lead != "void" {
        tags.push("@return".to_owned());
    }
    let after = header[close + 1..].trim_start();
    if let Some(list) = after.strip_prefix("throws").filter(|l| l.starts_with(char::is_whitespace)) {
        for exception in split_top_level(list) {
            let exception = exception.trim();
            if !exception.is_empty() {
                tags.push(format!("@throws {exception}"));
            }
        }
    }
    tags
}

/// The offset of the bracket closing the one at `open` in `s`.
fn matching(s: &str, open: usize) -> Option<usize> {
    let mut depth = 0i32;
    for (i, c) in s[open..].char_indices() {
        match c {
            '(' | '<' | '[' | '{' => depth += 1,
            ')' | '>' | ']' | '}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(open + i);
                }
            }
            _ => {}
        }
    }
    None
}

/// The first `(` of `s` outside `<>`.
fn top_level_paren(s: &str) -> Option<usize> {
    let mut depth = 0i32;
    for (i, c) in s.char_indices() {
        match c {
            '<' => depth += 1,
            '>' => depth -= 1,
            '(' if depth <= 0 => return Some(i),
            _ => {}
        }
    }
    None
}

/// `s` split at the commas outside brackets.
fn split_top_level(s: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut depth = 0i32;
    let mut start = 0;
    for (i, c) in s.char_indices() {
        match c {
            '(' | '<' | '[' | '{' => depth += 1,
            ')' | '>' | ']' | '}' => depth -= 1,
            ',' if depth == 0 => {
                parts.push(&s[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    parts.push(&s[start..]);
    parts
}

/// `s` without the annotations (and their arguments) in it.
fn strip_annotations(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(at) = rest.find('@') {
        out.push_str(&rest[..at]);
        let after = &rest[at + 1..];
        let name = after.find(|c: char| !(c.is_alphanumeric() || c == '_' || c == '.' || c == '$')).unwrap_or(after.len());
        rest = &after[name..];
        let trimmed = rest.trim_start();
        if trimmed.starts_with('(') {
            match matching(trimmed, 0) {
                Some(close) => rest = &trimmed[close + 1..],
                None => return out,
            }
        }
    }
    out.push_str(rest);
    out
}

/// Junction: where Enter at byte `at` of `line` splits a Java or Kotlin
/// string literal: the literal's start and end (past its closing quote) and
/// the split point, moved past an escape sequence the caret is in. `None`
/// when `at` isn't in an ordinary string's text: before its opening quote,
/// in a raw string or text block, a char literal, a comment, a Kotlin
/// template (`${…}`, `$name`), or a string the line doesn't close.
fn string_split_at(line: &str, at: usize, kotlin: bool) -> Option<(usize, usize, usize)> {
    enum Frame {
        Str(usize),
        Template(usize),
    }
    let bytes = line.as_bytes();
    let mut stack: Vec<Frame> = Vec::new();
    let mut found: Option<(usize, usize, usize)> = None;
    let mut i = 0;
    while i < bytes.len() {
        let in_string = matches!(stack.last(), Some(Frame::Str(_)));
        if found.is_none() && i >= at && i > 0 {
            // `at` fell on this position (or was skipped past, below).
            match stack.last() {
                Some(&Frame::Str(start)) if i == at && at > start => found = Some((start, stack.len(), at)),
                _ => return None,
            }
        }
        let rest = &line[i..];
        if in_string {
            let Some(&Frame::Str(start)) = stack.last() else { unreachable!() };
            if rest.starts_with('\\') {
                let len = if rest[1..].starts_with('u') { 6 } else { 2 };
                let end = (i + len).min(bytes.len());
                if found.is_none() && at > i && at < end {
                    found = Some((start, stack.len(), end));
                }
                i = end;
                continue;
            }
            if rest.starts_with('"') {
                stack.pop();
                if let Some((s, depth, split)) = found {
                    if s == start && depth == stack.len() + 1 {
                        return Some((start, i + 1, split));
                    }
                }
                i += 1;
                continue;
            }
            if kotlin && rest.starts_with("${") {
                if found.is_none() && at == i + 1 {
                    return None;
                }
                stack.push(Frame::Template(0));
                i += 2;
                continue;
            }
            if kotlin && rest.starts_with('$') {
                let name = rest[1..].find(|c: char| !(c.is_alphanumeric() || c == '_')).map_or(rest.len() - 1, |n| n);
                if name > 0 && rest[1..].starts_with(|c: char| c.is_alphabetic() || c == '_') {
                    if found.is_none() && at > i && at < i + 1 + name {
                        return None;
                    }
                    i += 1 + name;
                    continue;
                }
            }
            i += rest.chars().next().map_or(1, char::len_utf8);
            continue;
        }
        // Code, at the top level or in a template.
        if rest.starts_with("\"\"\"") {
            let close = line[i + 3..].find("\"\"\"").map(|n| i + 3 + n + 3)?;
            if found.is_none() && at > i && at < close {
                return None;
            }
            i = close;
            continue;
        }
        if rest.starts_with('"') {
            stack.push(Frame::Str(i));
            i += 1;
            continue;
        }
        if rest.starts_with('\'') {
            let mut j = i + 1;
            while j < bytes.len() && bytes[j] != b'\'' {
                j += if bytes[j] == b'\\' { 2 } else { 1 };
            }
            if found.is_none() && at > i && at <= j {
                return None;
            }
            i = (j + 1).min(bytes.len());
            continue;
        }
        if rest.starts_with("//") {
            return None;
        }
        if rest.starts_with("/*") {
            let close = line[i + 2..].find("*/").map(|n| i + 2 + n + 2)?;
            if found.is_none() && at > i && at < close {
                return None;
            }
            i = close;
            continue;
        }
        match (rest.as_bytes()[0], stack.last_mut()) {
            (b'{', Some(Frame::Template(depth))) => *depth += 1,
            (b'}', Some(Frame::Template(0))) => {
                stack.pop();
            }
            (b'}', Some(Frame::Template(depth))) => *depth -= 1,
            _ => {}
        }
        i += rest.chars().next().map_or(1, char::len_utf8);
    }
    None
}

/// Junction: in a Javadoc line `* @param name  text` (or `@throws`,
/// `@exception`), the byte column where the description starts.
fn javadoc_description_column(line: &str) -> Option<usize> {
    let star = line.find('*')?;
    let after_star = &line[star + 1..];
    let tag_at = star + 1 + after_star.len() - after_star.trim_start().len();
    let rest = &line[tag_at..];
    let tag = ["@param", "@throws", "@exception"].into_iter().find(|t| rest.starts_with(t))?;
    let mut at = tag_at + tag.len();
    let spaces = |s: &str| s.len() - s.trim_start_matches([' ', '\t']).len();
    let gap = spaces(&line[at..]);
    if gap == 0 {
        return None;
    }
    at += gap;
    at += line[at..].find([' ', '\t'])?;
    let gap = spaces(&line[at..]);
    at += gap;
    (gap > 0 && at < line.trim_end().len()).then_some(at)
}

/// Junction: whether a Kotlin `{` whose line text before it is `before`
/// opens a lambda (`foo {`, `bar(1) {`, `= {`, `({`) rather than a block or
/// a declaration body (`if (x) {`, `else {`, `class A {`, `fun f() {`).
/// Lexical, like Junction's other Smart Keys: only the current line counts.
fn kotlin_brace_opens_lambda(before: &str) -> bool {
    let mut seg = before.trim_end();
    if let Some(at) = seg.rfind(['{', '}', ';']) {
        seg = &seg[at + 1..];
    }
    let assignment = seg.char_indices().rev().find(|&(i, c)| {
        c == '=' && !seg[..i].ends_with(['=', '!', '<', '>']) && !seg[i + 1..].starts_with(['=', '>'])
    });
    if let Some((at, _)) = assignment {
        if seg[at + 1..].trim().is_empty() {
            return true;
        }
        seg = &seg[at + 1..];
    }
    let seg = seg.trim();
    let is_word = |c: char| c.is_alphanumeric() || c == '_';
    let words = |s: &str| s.split(|c: char| !is_word(c)).filter(|w| !w.is_empty()).map(str::to_owned).collect::<Vec<_>>();
    let declares = |s: &str| {
        words(s).iter().any(|w| matches!(w.as_str(), "class" | "interface" | "object" | "fun" | "constructor" | "init"))
    };
    let Some(last) = seg.chars().last() else {
        return false;
    };
    match last {
        '(' | ',' => true,
        ')' => {
            let mut depth = 0;
            let Some(open) = seg.char_indices().rev().find_map(|(i, c)| {
                match c {
                    ')' => depth += 1,
                    '(' => {
                        depth -= 1;
                        if depth == 0 {
                            return Some(i);
                        }
                    }
                    _ => {}
                }
                None
            }) else {
                return false;
            };
            let head = seg[..open].trim_end();
            let word = &head[head.trim_end_matches(is_word).len()..];
            !matches!(word, "if" | "for" | "while" | "catch" | "when" | "get" | "set" | "constructor" | "init")
                && !declares(head)
        }
        '>' => !seg.ends_with("->") && !declares(seg),
        c if is_word(c) => {
            let word = &seg[seg.trim_end_matches(is_word).len()..];
            !matches!(word, "else" | "try" | "finally" | "do" | "init" | "when" | "object" | "companion" | "get" | "set")
                && !declares(seg)
        }
        _ => false,
    }
}

/// Junction: whether a Kotlin file's `{` and `}` outside comments, strings
/// and characters balance, so Backspace may take an empty lambda's `}` with
/// its `{` without eating a brace that closes an outer block.
fn kotlin_braces_balanced(src: &str) -> bool {
    enum Mode {
        Str,
        Raw,
        Template(i64),
    }
    let b = src.as_bytes();
    let mut stack: Vec<Mode> = Vec::new();
    let mut depth = 0i64;
    let mut i = 0;
    while i < b.len() {
        match stack.last() {
            Some(Mode::Str) | Some(Mode::Raw) => {
                let raw = matches!(stack.last(), Some(Mode::Raw));
                if !raw && b[i] == b'\\' {
                    i += 2;
                    continue;
                }
                if b[i] == b'$' && b.get(i + 1) == Some(&b'{') {
                    stack.push(Mode::Template(depth));
                    depth += 1;
                    i += 2;
                    continue;
                }
                if raw && b[i..].starts_with(b"\"\"\"") {
                    i += 3;
                    while b.get(i) == Some(&b'"') {
                        i += 1;
                    }
                    stack.pop();
                    continue;
                }
                if !raw && (b[i] == b'"' || b[i] == b'\n') {
                    stack.pop();
                }
                i += 1;
            }
            _ => {
                if b[i..].starts_with(b"//") {
                    i += b[i..].iter().position(|&c| c == b'\n').unwrap_or(b.len() - i);
                    continue;
                }
                if b[i..].starts_with(b"/*") {
                    let mut nest = 0;
                    while i < b.len() {
                        if b[i..].starts_with(b"/*") {
                            nest += 1;
                            i += 2;
                        } else if b[i..].starts_with(b"*/") {
                            nest -= 1;
                            i += 2;
                            if nest == 0 {
                                break;
                            }
                        } else {
                            i += 1;
                        }
                    }
                    continue;
                }
                match b[i] {
                    b'"' if b[i..].starts_with(b"\"\"\"") => {
                        stack.push(Mode::Raw);
                        i += 3;
                        continue;
                    }
                    b'"' => stack.push(Mode::Str),
                    b'\'' => {
                        let mut j = i + 1;
                        while j < b.len() && b[j] != b'\'' && b[j] != b'\n' {
                            j += if b[j] == b'\\' { 2 } else { 1 };
                        }
                        i = j;
                    }
                    b'{' => depth += 1,
                    b'}' => {
                        depth -= 1;
                        if let Some(Mode::Template(at)) = stack.last()
                            && *at == depth
                        {
                            stack.pop();
                        } else if depth < 0 {
                            return false;
                        }
                    }
                    _ => {}
                }
                i += 1;
            }
        }
    }
    depth == 0
}

/// Junction: where IntelliJ's Kotlin `dataClassValParameterInsert` puts a
/// `val` when `,` or `)` is typed at the end of `text`: before the name of
/// the parameter just written in a data, inline or value class's primary
/// constructor, when it has a type (`x: Int`, `x: A<B> = a`) and no `val`
/// or `var`. `None` anywhere else, or when the type is missing or unfinished.
fn kotlin_val_insert_offset(text: &str) -> Option<usize> {
    let b = text.as_bytes();
    let is_word = |c: u8| c.is_ascii_alphanumeric() || c == b'_' || c >= 0x80;
    let skip_ws = |mut i: usize| {
        while i < b.len() && b[i].is_ascii_whitespace() {
            i += 1;
        }
        i
    };
    let word_end = |mut i: usize| {
        while i < b.len() && is_word(b[i]) {
            i += 1;
        }
        i
    };
    // The last `data|inline|value class Name<…> [modifier] [constructor](`.
    let mut list = None;
    for (at, _) in text.match_indices("class") {
        if at > 0 && is_word(b[at - 1]) || b.get(at + 5).is_some_and(|&c| is_word(c)) {
            continue;
        }
        let head = text[..at].trim_end();
        let kind = &head[head.trim_end_matches(|c: char| c.is_alphanumeric() || c == '_').len()..];
        if !matches!(kind, "data" | "inline" | "value") {
            continue;
        }
        let mut i = skip_ws(at + 5);
        let name = word_end(i);
        if name == i {
            continue;
        }
        i = skip_ws(name);
        if b.get(i) == Some(&b'<') {
            let mut depth = 0;
            while i < b.len() {
                match b[i] {
                    b'<' => depth += 1,
                    b'>' => {
                        depth -= 1;
                        if depth == 0 {
                            break;
                        }
                    }
                    _ => {}
                }
                i += 1;
            }
            i = skip_ws(i + 1);
        }
        loop {
            let end = word_end(i);
            if matches!(&text[i..end], "private" | "protected" | "internal" | "public" | "constructor") {
                i = skip_ws(end);
            } else {
                break;
            }
        }
        if b.get(i) == Some(&b'(') {
            list = Some(i + 1);
        }
    }
    let list = list?;
    // The parameter being written: from the last top-level comma.
    let (mut i, mut start, mut depth, mut angle, mut bad) = (list, list, 0i32, 0i32, false);
    while i < b.len() {
        if text[i..].starts_with("//") {
            i += text[i..].find('\n').unwrap_or(b.len() - i);
            continue;
        }
        if text[i..].starts_with("/*") {
            i += text[i + 2..].find("*/").map_or(b.len() - i, |n| n + 4);
            continue;
        }
        match b[i] {
            b'"' => {
                i += 1;
                while i < b.len() && b[i] != b'"' {
                    i += if b[i] == b'\\' { 2 } else { 1 };
                }
            }
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' if depth > 0 => depth -= 1,
            b')' => return None,
            b'<' if depth == 0 => angle += 1,
            b'>' if depth == 0 && i > 0 && b[i - 1] != b'-' => {
                angle -= 1;
                bad |= angle < 0;
            }
            b',' if depth == 0 && angle == 0 => {
                start = i + 1;
                bad = false;
            }
            _ => {}
        }
        i += 1;
    }
    if depth != 0 || angle != 0 || bad {
        return None;
    }
    // Past comments, annotations and modifiers to the name.
    let skip = |mut i: usize| loop {
        i = skip_ws(i);
        if text[i..].starts_with("/*") {
            i += text[i + 2..].find("*/").map_or(b.len() - i, |n| n + 4);
        } else if text[i..].starts_with("//") {
            i += text[i..].find('\n').unwrap_or(b.len() - i);
        } else {
            return i;
        }
    };
    let mut i = skip(start);
    loop {
        if b.get(i) == Some(&b'@') {
            i = word_end(i + 1);
            while b.get(i) == Some(&b'.') || b.get(i) == Some(&b':') {
                i = word_end(i + 1);
            }
            if b.get(i) == Some(&b'(') {
                i += text[i..].find(')')? + 1;
            }
            i = skip(i);
            continue;
        }
        let end = word_end(i);
        match &text[i..end] {
            "val" | "var" => return None,
            "private" | "protected" | "internal" | "public" | "override" | "open" | "final" | "vararg" | "noinline" | "crossinline" if end < b.len() && b[end].is_ascii_whitespace() => i = skip(end),
            _ => break,
        }
    }
    let name_at = i;
    let name_end = if b.get(i) == Some(&b'`') { i + 1 + text[i + 1..].find('`')? + 1 } else { word_end(i) };
    if name_end == name_at {
        return None;
    }
    let colon = skip(name_end);
    if b.get(colon) != Some(&b':') {
        return None;
    }
    (skip(colon + 1) < b.len()).then_some(name_at)
}

/// Junction: `text` without its `//` and `/* */` comments, each replaced
/// by a space. One pass: a search per comment for the next one of either
/// kind made a comment-heavy window quadratic.
/// Junction: whether a string or character literal in `line`, the rest of
/// a Java line from a newly typed quote on, is left open, as
/// `SimpleTokenSetQuoteHandler.hasNonClosedLiteral` scans the line's tokens.
/// A text block counts as closed when its `"""` ends it on the same line;
/// a comment ends the scan.
fn java_line_leaves_literal_open(line: &str) -> bool {
    let b = line.as_bytes();
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            // A text block runs on to its closing `"""`, if any.
            b'"' if b[i..].starts_with(b"\"\"\"") => return !line[i + 3..].contains("\"\"\""),
            quote @ (b'"' | b'\'') => {
                i += 1;
                loop {
                    match b.get(i) {
                        None => return true,
                        Some(b'\\') => i += 2,
                        Some(&c) if c == quote => break,
                        Some(_) => i += 1,
                    }
                }
            }
            b'/' if b.get(i + 1) == Some(&b'/') => return false,
            b'/' if b.get(i + 1) == Some(&b'*') => match line[i + 2..].find("*/") {
                Some(end) => i += 2 + end + 1,
                None => return false,
            },
            _ => {}
        }
        i += 1;
    }
    false
}

/// Junction: what a line before the caret ends with, when it is a control
/// statement waiting for what follows: its keyword alone (`if`, `while`,
/// `for`), or a complete header (`if (a)`, `while (b)`, `for (…)`, `else`,
/// `do`) whose body comes next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ControlHeader {
    Keyword,
    Complete,
}

fn control_header_before(before: &str) -> Option<ControlHeader> {
    fn last_word(s: &str) -> Option<&str> {
        let word = &s[s.trim_end_matches(|c: char| c.is_alphanumeric() || c == '_').len()..];
        let head = s[..s.len() - word.len()].trim_end();
        // A word on its own, not a member such as `x.do`.
        (!head.ends_with('.')).then_some(word)
    }
    match last_word(before)? {
        "if" | "while" | "for" => return Some(ControlHeader::Keyword),
        "else" | "do" => return Some(ControlHeader::Complete),
        _ => {}
    }
    if !before.ends_with(')') {
        return None;
    }
    let mut depth = 0usize;
    let open = before.char_indices().rev().find_map(|(i, c)| {
        match c {
            ')' => depth += 1,
            '(' => {
                depth -= 1;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
        None
    })?;
    matches!(last_word(before[..open].trim_end())?, "if" | "while" | "for").then_some(ControlHeader::Complete)
}

fn strip_c_comments(text: &str) -> String {
    let b = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let (mut copied, mut i) = (0, 0);
    while i + 1 < b.len() {
        if b[i] != b'/' || !matches!(b[i + 1], b'/' | b'*') {
            i += 1;
            continue;
        }
        out.push_str(&text[copied..i]);
        out.push(' ');
        i = if b[i + 1] == b'/' {
            text[i..].find('\n').map_or(b.len(), |n| i + n)
        } else {
            text[i + 2..].find("*/").map_or(b.len(), |n| i + 2 + n + 2)
        };
        copied = i;
    }
    out.push_str(&text[copied..]);
    out
}

/// Junction: `text` from its first character that is neither whitespace
/// nor inside a leading `//` or `/* */` comment.
fn skip_c_comments(mut text: &str) -> &str {
    loop {
        text = text.trim_start();
        if text.starts_with("//") {
            text = text.find('\n').map_or("", |n| &text[n..]);
        } else if let Some(body) = text.strip_prefix("/*") {
            text = body.find("*/").map_or("", |n| &body[n + 2..]);
        } else {
            return text;
        }
    }
}

/// Junction: what comes before a Java `{` back to the previous `;`, `{` or
/// `}`, without comments and trimmed: `void f()`, `class A extends B`,
/// `x -> `, `new Runnable()`.
fn java_brace_header(before: &str) -> String {
    let code = strip_c_comments(before);
    let start = code.rfind([';', '{', '}']).map_or(0, |at| at + 1);
    code[start..].trim().to_owned()
}

/// Junction: whether a Java `{` after `header` opens a class body: a
/// class, interface, enum or record declaration, or an anonymous class.
fn java_header_opens_class_body(header: &str) -> bool {
    let words: Vec<&str> = header.split(|c: char| !c.is_alphanumeric() && c != '_').filter(|w| !w.is_empty()).collect();
    if words.iter().any(|w| matches!(*w, "class" | "interface" | "enum" | "record")) {
        return true;
    }
    // `new Foo<Bar>(args)`: the call's `(` right after the created type.
    if !header.ends_with(')') {
        return false;
    }
    let mut depth = 0;
    let Some(open) = header.char_indices().rev().find_map(|(i, c)| {
        match c {
            ')' => depth += 1,
            '(' => {
                depth -= 1;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
        None
    }) else {
        return false;
    };
    let head = header[..open].trim_end();
    let head = head.trim_end_matches(|c: char| c.is_alphanumeric() || matches!(c, '_' | '.' | '$' | '<' | '>' | '?' | ',' | ' '));
    let new_at = header[..open].rfind("new ");
    new_at.is_some_and(|n| head.len() <= n + 4 && (n == 0 || !header[..n].ends_with(|c: char| c.is_alphanumeric() || c == '_')))
}
