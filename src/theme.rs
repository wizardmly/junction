//! IntelliJ "Int UI" (new UI) colors, with translucent panels for the glass look.

use gpui_kit::component::{Theme, ThemeMode};
use gpui_kit::{App, Global, Hsla, Rgba, px, rgb};

fn hex(value: u32) -> Hsla {
    rgb(value).into()
}

fn hex_alpha(value: u32, alpha: f32) -> Hsla {
    let mut color: Hsla = Rgba::from(rgb(value)).into();
    color.a = alpha;
    color
}

/// Every color the client paints. Names follow IntelliJ's UI keys where one exists.
#[derive(Clone, Debug)]
pub struct Palette {
    pub dark: bool,
    /// Painted behind everything; translucent so the OS backdrop shows through.
    pub window: Hsla,
    /// Tool window and editor surfaces, slightly more opaque than `window`.
    pub panel: Hsla,
    pub toolbar: Hsla,
    pub border: Hsla,
    pub text: Hsla,
    /// Code no style colors, in an editor (`TEXT` of the color scheme).
    pub editor_text: Hsla,
    pub text_secondary: Hsla,
    pub text_disabled: Hsla,
    pub hover: Hsla,
    pub selection: Hsla,
    pub selection_inactive: Hsla,
    pub accent: Hsla,
    pub link: Hsla,
    // VCS file status colors (FileStatus.*).
    pub status_modified: Hsla,
    pub status_added: Hsla,
    pub status_deleted: Hsla,
    pub status_unversioned: Hsla,
    pub status_conflict: Hsla,
    pub status_renamed: Hsla,
    // Log reference labels.
    pub ref_head: Hsla,
    pub ref_local: Hsla,
    pub ref_remote: Hsla,
    pub ref_tag: Hsla,
    /// Log graph lane colors, in IntelliJ's order.
    pub graph: [Hsla; 8],
    pub diff_inserted: Hsla,
    pub diff_deleted: Hsla,
    pub diff_header: Hsla,
    pub diff_modified: Hsla,
    /// Changed words inside inserted / deleted / modified lines.
    pub diff_inserted_word: Hsla,
    pub diff_deleted_word: Hsla,
    pub diff_modified_word: Hsla,
    /// Edges of change blocks in the diff divider and empty-side markers.
    pub diff_inserted_border: Hsla,
    pub diff_deleted_border: Hsla,
    pub diff_modified_border: Hsla,
    /// Merge conflicts.
    pub diff_conflict: Hsla,
    pub diff_conflict_word: Hsla,
    pub diff_conflict_border: Hsla,
    /// Editor Find highlights (IntelliJ's "Search result").
    pub search_match: Hsla,
}

impl Global for Palette {}

impl Palette {
    pub fn dark() -> Self {
        Self {
            dark: true,
            window: hex_alpha(0x1e1f22, 0.80),
            panel: hex_alpha(0x2b2d30, 0.78),
            toolbar: hex_alpha(0x2b2d30, 0.86),
            border: hex(0x1e1f22),
            text: hex(0xdfe1e5),
            editor_text: hex(0xbcbec4),
            text_secondary: hex(0x868a91),
            text_disabled: hex(0x5a5d63),
            hover: hex_alpha(0xdfe1e5, 0.07),
            selection: hex(0x2e436e),
            selection_inactive: hex(0x393b40),
            accent: hex(0x3574f0),
            link: hex(0x548af7),
            status_modified: hex(0x6c9fe8),
            status_added: hex(0x73bd79),
            status_deleted: hex(0x868a91),
            status_unversioned: hex(0xd5756c),
            status_conflict: hex(0xde6a66),
            status_renamed: hex(0x6c9fe8),
            ref_head: hex(0xe9b34a),
            ref_local: hex(0x73bd79),
            ref_remote: hex(0xb189f5),
            ref_tag: hex(0xa8adbd),
            graph: [
                hex(0x548af7),
                hex(0x73bd79),
                hex(0xe08855),
                hex(0xc77dbb),
                hex(0x2fc2cf),
                hex(0xf2c55c),
                hex(0xa571e6),
                hex(0xe55765),
            ],
            // IntelliJ's dark diff colors: modified blue, inserted green, deleted gray.
            diff_inserted: hex_alpha(0x2c4a33, 0.92),
            diff_deleted: hex_alpha(0x434547, 0.92),
            diff_header: hex_alpha(0x3574f0, 0.18),
            diff_modified: hex_alpha(0x2a3b56, 0.92),
            diff_inserted_word: hex(0x3d6b45),
            diff_deleted_word: hex(0x5d6063),
            diff_modified_word: hex(0x3d5a85),
            diff_inserted_border: hex(0x4f8a59),
            diff_deleted_border: hex(0x6e7174),
            diff_modified_border: hex(0x4b6ea3),
            diff_conflict: hex_alpha(0x5a3434, 0.92),
            diff_conflict_word: hex(0x7d4545),
            diff_conflict_border: hex(0x9a5555),
            search_match: hex(0x32593d),
        }
    }

    pub fn light() -> Self {
        Self {
            dark: false,
            window: hex_alpha(0xf7f8fa, 0.80),
            panel: hex_alpha(0xffffff, 0.75),
            toolbar: hex_alpha(0xf7f8fa, 0.86),
            border: hex(0xebecf0),
            text: hex(0x000000),
            editor_text: hex(0x080808),
            text_secondary: hex(0x818594),
            text_disabled: hex(0xa8adbd),
            hover: hex_alpha(0x000000, 0.05),
            selection: hex(0xd4e2ff),
            selection_inactive: hex(0xdfe1e5),
            accent: hex(0x3574f0),
            link: hex(0x2e55a3),
            status_modified: hex(0x0a7aff),
            status_added: hex(0x208a3c),
            status_deleted: hex(0x6c707e),
            status_unversioned: hex(0xc94f4f),
            status_conflict: hex(0xd52020),
            status_renamed: hex(0x0a7aff),
            ref_head: hex(0xc27d04),
            ref_local: hex(0x208a3c),
            ref_remote: hex(0x8350d6),
            ref_tag: hex(0x6c707e),
            graph: [
                hex(0x3574f0),
                hex(0x208a3c),
                hex(0xe56d17),
                hex(0xc252b0),
                hex(0x0fa3a3),
                hex(0xc29a00),
                hex(0x8350d6),
                hex(0xd52020),
            ],
            // IntelliJ's light diff colors: modified blue, inserted green, deleted gray.
            diff_inserted: hex(0xd2f0d3),
            diff_deleted: hex(0xe7e7e7),
            diff_header: hex_alpha(0x3574f0, 0.12),
            diff_modified: hex(0xe3ecfb),
            diff_inserted_word: hex(0xade3ad),
            diff_deleted_word: hex(0xcbcbcb),
            diff_modified_word: hex(0xc0d4f7),
            diff_inserted_border: hex(0x8fd18f),
            diff_deleted_border: hex(0xb8b8b8),
            diff_modified_border: hex(0x9fbbe8),
            diff_conflict: hex(0xffdcdc),
            diff_conflict_word: hex(0xffb3b3),
            diff_conflict_border: hex(0xeb9a9a),
            search_match: hex(0xf2c94c),
        }
    }

    pub fn graph_color(&self, index: usize) -> Hsla {
        self.graph[index % self.graph.len()]
    }
}

pub trait ActivePalette {
    fn palette(&self) -> &Palette;
}

impl ActivePalette for App {
    fn palette(&self) -> &Palette {
        self.global::<Palette>()
    }
}

/// Installs the palette and aligns the component library's theme with it, so
/// inputs, menus and popovers match the IntelliJ surfaces around them.
/// Light or dark from the settings: their own choice, or the system's when
/// the theme is "Sync with OS".
pub fn effective_dark(cx: &App) -> bool {
    let settings = crate::settings::Settings::get(cx);
    if settings.theme_follows_system {
        // macOS and Windows report the system setting directly (and on a
        // change, through the windows' appearance callbacks). On Linux the
        // XDG portal's answer arrives after startup and is missing without a
        // portal, so a light answer is checked against the desktop's own.
        matches!(cx.window_appearance(), gpui_kit::WindowAppearance::Dark | gpui_kit::WindowAppearance::VibrantDark)
            || (cfg!(any(target_os = "linux", target_os = "freebsd")) && linux_prefers_dark())
    } else {
        settings.dark
    }
}

/// GNOME's color scheme, else a dark GTK theme (`GTK_THEME` or GNOME's
/// theme name), as IntelliJ's Linux "Sync with OS" reads them.
fn linux_prefers_dark() -> bool {
    if let Ok(theme) = std::env::var("GTK_THEME") {
        return theme.to_lowercase().contains("dark");
    }
    let gsettings = |key: &str| {
        std::process::Command::new("gsettings")
            .args(["get", "org.gnome.desktop.interface", key])
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().trim_matches('\'').to_lowercase())
    };
    match gsettings("color-scheme").as_deref() {
        Some("prefer-dark") => true,
        Some("prefer-light") => false,
        _ => gsettings("gtk-theme").is_some_and(|t| t.contains("dark")),
    }
}

/// Re-applies the theme after a settings or system appearance change.
pub fn refresh(cx: &mut App) {
    let dark = effective_dark(cx);
    if cx.try_global::<Palette>().is_none_or(|p| p.dark != dark) {
        apply(dark, cx);
    }
}

pub fn apply(dark: bool, cx: &mut App) {
    let palette = if dark { Palette::dark() } else { Palette::light() };
    Theme::change(if dark { ThemeMode::Dark } else { ThemeMode::Light }, None, cx);
    let p = palette.clone();
    Theme::update(cx, move |theme| {
        theme.font_size = px(13.);
        theme.radius = px(4.);
        theme.shadow = true;
        // Component surfaces (dialogs, menus) stay opaque so text behind them
        // doesn't show through; the glass comes from our own panels.
        theme.background = if p.dark { hex(0x2b2d30) } else { hex(0xf7f8fa) };
        theme.overlay = if p.dark { hex_alpha(0x000000, 0.35) } else { hex_alpha(0x000000, 0.15) };
        theme.foreground = p.text;
        theme.border = if p.dark { hex(0x393b40) } else { hex(0xdfe1e5) };
        theme.muted_foreground = p.text_secondary;
        theme.list_active = p.selection;
        theme.list_active_border = p.selection;
        theme.list_hover = p.hover;
        // IntelliJ's default button (and checked box): white on blue, no
        // lighter under the mouse.
        let (pressed, on_accent) = (hex(0x2f67d8), hex(0xffffff));
        theme.primary = p.accent;
        theme.primary_hover = p.accent;
        theme.primary_active = pressed;
        theme.primary_foreground = on_accent;
        theme.button_primary = p.accent;
        theme.button_primary_hover = p.accent;
        theme.button_primary_active = pressed;
        theme.button_primary_foreground = on_accent;
        theme.ring = p.accent;
        // Translucent: TextView paints the selection over its glyphs.
        theme.selection = if p.dark { hex_alpha(0x2f65ca, 0.55) } else { hex_alpha(0x2e8bff, 0.4) };
        theme.title_bar = p.toolbar;
        theme.title_bar_border = p.border;
        theme.popover = if p.dark { hex(0x2b2d30) } else { hex(0xffffff) };
        theme.input = if p.dark { hex(0x4e5157) } else { hex(0xc9ccd6) };
        // IntelliJ's balloons rise from the bottom right, above the status
        // bar, clear of the conflict banner and dialog buttons up top.
        theme.notification.placement = gpui_kit::Anchor::BottomRight;
        theme.notification.margins.bottom = px(40.);
        theme.highlight_theme = std::sync::Arc::new(editor_colors(p.dark));
    });
    cx.set_global(palette);
    // Panels drawn from their last frame pick up the new colors too.
    cx.refresh_windows();
}

/// Android Studio's editor color schemes (new UI "Dark" and "Light"): the
/// colors IntelliJ gives Kotlin and Java, applied to every language.
pub(crate) fn editor_colors(dark: bool) -> gpui_kit::component::highlighter::HighlightTheme {
    // (keyword, string, number, comment, doc comment, declaration, field,
    //  annotation / macro, tag, escape, text, background)
    let c = if dark {
        ["#cf8e6d", "#6aab73", "#2aacb8", "#7a7e85", "#5f826b", "#56a8f5", "#c77dbb", "#b3ae60", "#d5b778", "#cf8e6d", "#bcbec4", "#1e1f22"]
    } else {
        ["#0033b3", "#067d17", "#1750eb", "#8c8c8c", "#8c8c8c", "#00627a", "#871094", "#9e880d", "#0033b3", "#0037a6", "#080808", "#ffffff"]
    };
    let [keyword, string, number, comment, doc, function, field, annotation, tag, escape, text, background] = c;
    let (line_number, active_line_number, active_line) =
        if dark { ("#4b5059", "#a1a3ab", "#26282e") } else { ("#aeb3c2", "#767a8a", "#f5f8fe") };
    let style = |color: &str| serde_json::json!({ "color": color });
    let italic = |color: &str| serde_json::json!({ "color": color, "font_style": "italic" });
    let bold = |color: &str| serde_json::json!({ "color": color, "font_weight": 700 });
    let mut json = serde_json::json!({
        "name": if dark { "Android Studio Dark" } else { "Android Studio Light" },
        "appearance": if dark { "dark" } else { "light" },
        "style": {
            "editor.background": background,
            "editor.foreground": text,
            "editor.active_line.background": active_line,
            "editor.line_number": line_number,
            "editor.active_line_number": active_line_number,
            "syntax": {
                "attribute": style(annotation),
                "boolean": style(keyword),
                "comment": if dark { style(comment) } else { italic(comment) },
                "comment_doc": italic(doc),
                "constant": italic(field),
                "embedded": style(text),
                "emphasis": italic(text),
                "emphasis.strong": bold(text),
                "enum": italic(field),
                "function": style(function),
                "keyword": style(keyword),
                "label": style(annotation),
                "link_text": style(function),
                "link_uri": style(string),
                "number": style(number),
                "preproc": style(annotation),
                "property": style(field),
                "punctuation.list_marker": style(keyword),
                "punctuation.special": style(keyword),
                "string": style(string),
                "string.escape": style(escape),
                "string.regex": style(string),
                "string.special": style(string),
                "string.special.symbol": style(field),
                "tag": style(tag),
                "tag.doctype": style(keyword),
                "text.code.span": style(string),
                "text.literal": style(string),
                "title": bold(keyword),
                "variable.special": style(keyword),
                "variant": italic(field),
            },
        },
    });
    // Kotlin's and Java's own (Default_Kotlin.xml and the "expUI" schemes).
    let underline = |color: &str| serde_json::json!({ "underline": color });
    let of_languages = if dark {
        [
            ("argument", style("#56c1d6")),
            ("comment.doc.link", style("#abadb3")),
            ("comment.doc.markup", italic("#68a67e")),
            ("comment.doc.reference", italic(text)),
            ("comment.doc.tag", italic("#67a37c")),
            ("function.composable", style("#6bb38a")),
            ("function.dsl1", style(keyword)),
            ("function.dsl2", style("#c77dbb")),
            ("function.dsl3", style("#0da19e")),
            ("function.dsl4", style("#b3ae60")),
            ("function.extension", italic("#57aaf7")),
            ("function.member", style(text)),
            ("function.static", serde_json::json!({ "font_style": "italic" })),
            ("function.top", italic(text)),
            ("label.name", style("#32b8af")),
            ("type.parameter", style("#16baac")),
            ("variable.captured", serde_json::json!({ "color": field, "underline": "#9e6294" })),
            ("variable.mutable", underline("#84868c")),
            ("variable.reassigned", underline("#84868c")),
            ("variable.smartcast", serde_json::json!({ "background": "#1a3b2d" })),
        ]
    } else {
        [
            ("argument", style("#4a86e8")),
            ("comment.doc.link", italic("#3d3d3d")),
            ("comment.doc.markup", serde_json::json!({ "background": "#e2ffe2" })),
            ("comment.doc.reference", italic("#000000")),
            ("comment.doc.tag", underline("#999999")),
            ("function.composable", style("#009900")),
            ("function.dsl1", style(keyword)),
            ("function.dsl2", style("#74118c")),
            ("function.dsl3", style("#008080")),
            ("function.dsl4", style("#800000")),
            ("function.extension", italic("#00627a")),
            ("function.member", style(text)),
            ("function.static", serde_json::json!({ "font_style": "italic" })),
            ("function.top", italic("#00627a")),
            ("label.name", style("#4a86e8")),
            ("type.parameter", style("#007e8a")),
            ("variable.captured", style("#851691")),
            ("variable.mutable", underline("#000000")),
            ("variable.reassigned", underline("#909090")),
            ("variable.smartcast", serde_json::json!({ "background": "#dbffdb" })),
        ]
    };
    for (name, style) in of_languages {
        json["style"]["syntax"][name] = style;
    }
    serde_json::from_value(json).expect("editor colors")
}

#[cfg(test)]
#[test]
fn editor_colors_parse() {
    for dark in [false, true] {
        let theme = editor_colors(dark);
        let syntax = &theme.style.syntax;
        assert!(syntax.keyword.is_some() && syntax.argument.is_some() && syntax.label_name.is_some());
        for name in ["composable", "dsl1", "dsl2", "dsl3", "dsl4", "extension", "member", "top"] {
            let style = syntax.style(&format!("function.{name}"));
            assert!(style.is_some_and(|style| style != syntax.style("function").unwrap()), "{name}");
        }
        assert!(syntax.style("variable.mutable").is_some_and(|s| s.underline.is_some() && s.color.is_none()));
        assert!(syntax.style("variable.smartcast").is_some_and(|s| s.background_color.is_some() && s.color.is_none()));
        assert!(theme.style.editor_background.is_some());
    }
}
