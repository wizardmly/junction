//! Language-specific bracket pairing and indentation rules.

use gpui::SharedString;
use regex::Regex;
use std::sync::Arc;

use super::SyntaxContext;

/// A structural pair, used for indentation and splitting Enter between delimiters.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct BracketPair {
    pub open: SharedString,
    pub close: SharedString,
}

impl BracketPair {
    pub fn new(open: impl Into<SharedString>, close: impl Into<SharedString>) -> Self {
        Self {
            open: open.into(),
            close: close.into(),
        }
    }
}

/// An automatic closing pair and the syntax contexts in which insertion is disabled.
/// Empty delimiters are ignored. Strings support delimiters such as `/*` and `*/`.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct AutoClosingPair {
    pub open: SharedString,
    pub close: SharedString,
    pub not_in: Vec<SyntaxContext>,
}

impl AutoClosingPair {
    pub fn new(open: impl Into<SharedString>, close: impl Into<SharedString>) -> Self {
        Self {
            open: open.into(),
            close: close.into(),
            not_in: Vec::new(),
        }
    }

    pub fn not_in(mut self, contexts: impl IntoIterator<Item = SyntaxContext>) -> Self {
        self.not_in = contexts.into_iter().collect();
        self
    }
}

/// Language indentation patterns, using Rust's `regex` syntax.
/// Patterns are compiled by the caller, so invalid expressions are reported at setup.
/// Applied on Enter: increase matches text before the caret; decrease matches text
/// after it. This does not reformat existing lines or indentation on paste.
#[derive(Debug, Clone, Default)]
#[non_exhaustive]
pub struct IndentationRules {
    pub increase_indent_pattern: Option<Arc<Regex>>,
    pub decrease_indent_pattern: Option<Arc<Regex>>,
    /// Junction: text the increase pattern matches that still opens no
    /// indent (HTML's empty elements, `<br>`, `<meta …>`).
    pub except_increase_pattern: Option<Arc<Regex>>,
    /// Junction: Enter between text that opens an indent and text that
    /// closes it (`<a>|</a>`) puts the closer on a line of its own, as
    /// between brackets (IntelliJ's `EnterBetweenXmlTagsHandler`).
    pub split_on_enter: bool,
}

impl IndentationRules {
    pub fn new(increase: Regex, decrease: Regex) -> Self {
        Self {
            increase_indent_pattern: Some(Arc::new(increase)),
            decrease_indent_pattern: Some(Arc::new(decrease)),
            except_increase_pattern: None,
            split_on_enter: false,
        }
    }

    /// Junction: XML's or HTML's. A line ending with a start tag left open
    /// (not `/>`, an end tag, a comment or a declaration) indents the next
    /// one and a line starting with an end tag goes back a level, as
    /// IntelliJ's XML formatter places child elements; in HTML the empty
    /// elements (IntelliJ's `BasicHtmlUtil.EMPTY_TAGS_MAP`) have no children.
    pub fn markup(html: bool) -> Self {
        let except = if html {
            r"(?i)(/>|<(area|base|basefont|br|col|embed|frame|hr|meta|img|input|isindex|link|param|source|track|wbr)(\s[^<>]*)?>)\s*$"
        } else {
            r"/>\s*$"
        };
        let mut rules = Self::new(Regex::new(r"<[^/!?<>\s][^<>]*>\s*$").unwrap(), Regex::new(r"^\s*</").unwrap())
            .except_increase(Regex::new(except).unwrap());
        rules.split_on_enter = true;
        rules
    }

    /// Junction: text matching `except` opens no indent.
    pub fn except_increase(mut self, except: Regex) -> Self {
        self.except_increase_pattern = Some(Arc::new(except));
        self
    }
}

/// Declarative language editing rules, independent of editor preferences and parsers.
///
/// Mirrors the supported subset of Monaco's language configuration. `None` for
/// `auto_closing_pairs` uses `brackets`; `Some(vec![])` disables all automatic pairs.
/// Use the builders to configure a default value; additional language capabilities
/// can be added without breaking callers. Tree-sitter queries are configured in
/// the parser implementation, not in these rules.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct LanguageConfig {
    pub brackets: Vec<BracketPair>,
    pub auto_closing_pairs: Option<Vec<AutoClosingPair>>,
    /// Automatic insertion is allowed before these characters, whitespace, or EOF.
    pub auto_close_before: SharedString,
    pub indentation_rules: Option<IndentationRules>,
}

impl Default for LanguageConfig {
    fn default() -> Self {
        let brackets = vec![
            BracketPair::new("(", ")"),
            BracketPair::new("[", "]"),
            BracketPair::new("{", "}"),
        ];
        let mut pairs: Vec<_> = brackets
            .iter()
            .map(|p| {
                AutoClosingPair::new(p.open.clone(), p.close.clone())
                    .not_in([SyntaxContext::String, SyntaxContext::Comment])
            })
            .collect();
        pairs.extend(
            [
                AutoClosingPair::new("\"", "\""),
                AutoClosingPair::new("'", "'"),
            ]
            .into_iter()
            .map(|p| p.not_in([SyntaxContext::String, SyntaxContext::Comment])),
        );
        Self {
            brackets,
            auto_closing_pairs: Some(pairs),
            auto_close_before: ";:.,=}])>".into(),
            indentation_rules: None,
        }
    }
}

/// Junction: where Enter in a start tag spanning lines puts the new line,
/// relative to the tag's own line (see `markup_enter_anchor`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TagIndent {
    /// Lined up with the tag: after `/>` or an HTML void element.
    Align,
    /// A level deeper: a child, after the tag's `>`.
    Child,
    /// A continuation indent deeper: another attribute, inside the tag.
    Attribute,
}

impl LanguageConfig {
    pub fn brackets(mut self, pairs: impl IntoIterator<Item = BracketPair>) -> Self {
        self.brackets = pairs.into_iter().collect();
        self
    }
    pub fn auto_closing_pairs(mut self, pairs: impl IntoIterator<Item = AutoClosingPair>) -> Self {
        self.auto_closing_pairs = Some(pairs.into_iter().collect());
        self
    }
    pub fn auto_close_before(mut self, characters: impl Into<SharedString>) -> Self {
        self.auto_close_before = characters.into();
        self
    }
    pub fn indentation_rules(mut self, rules: IndentationRules) -> Self {
        self.indentation_rules = Some(rules);
        self
    }

    pub(crate) fn closing_pairs(&self) -> impl Iterator<Item = (&str, &str, &[SyntaxContext])> {
        let configured = self
            .auto_closing_pairs
            .as_ref()
            .into_iter()
            .flatten()
            .map(|p| (p.open.as_ref(), p.close.as_ref(), p.not_in.as_slice()));
        let fallback = self
            .brackets
            .iter()
            .filter(|_| self.auto_closing_pairs.is_none())
            .map(|p| (p.open.as_ref(), p.close.as_ref(), &[][..]));
        configured
            .chain(fallback)
            .filter(|(open, close, _)| !open.is_empty() && !close.is_empty())
    }

    pub(crate) fn opens_indent(&self, text: &str) -> bool {
        self.indentation_rules
            .as_ref()
            .and_then(|r| r.increase_indent_pattern.as_ref())
            .map_or_else(
                || {
                    self.brackets
                        .iter()
                        .any(|p| !p.open.is_empty() && text.trim_end().ends_with(p.open.as_ref()))
                },
                |r| {
                    r.is_match(text)
                        && !self
                            .indentation_rules
                            .as_ref()
                            .and_then(|r| r.except_increase_pattern.as_ref())
                            .is_some_and(|e| e.is_match(text))
                },
            )
    }

    /// Junction: whether Enter between `before` (the line up to the caret)
    /// and `after` (the rest of it) splits them like `{|}`.
    pub(crate) fn splits_on_enter(&self, before: &str, after: &str) -> bool {
        self.indentation_rules.as_ref().is_some_and(|r| r.split_on_enter)
            && before.ends_with('>')
            && after.starts_with("</")
            && self.opens_indent(before)
            && self.closes_indent(after)
    }

    /// Junction: Enter in markup after a start tag that spans lines, as
    /// Android Studio's XML style does it. `before` is the text up to the
    /// caret. Inside the tag's attributes the new line continues one level
    /// deeper than the tag's line; right after its `>` the content goes one
    /// level deeper, and after `/>` (or an HTML void element) it lines up
    /// with the tag. Returns the offset of the tag's `<` in `before` and
    /// whether to go one level deeper; `None` leaves Enter to the line rules.
    pub(crate) fn markup_enter_anchor(&self, before: &str) -> Option<(usize, TagIndent)> {
        if !self.indentation_rules.as_ref().is_some_and(|r| r.split_on_enter) {
            return None;
        }
        let lt = before.rfind('<')?;
        let tag = &before[lt..];
        if !tag[1..].starts_with(|c: char| c.is_alphabetic() || c == '_' || c == ':') || tag.contains("-->") {
            return None;
        }
        // The first `>` outside quoted attribute values ends the tag.
        let mut quote = None;
        let gt = tag.char_indices().find_map(|(i, c)| {
            match quote {
                Some(q) if c == q => quote = None,
                Some(_) => {}
                None if c == '"' || c == '\'' => quote = Some(c),
                None if c == '>' => return Some(i),
                None => {}
            }
            None
        });
        let Some(gt) = gt else {
            return Some((lt, TagIndent::Attribute));
        };
        // Content after the tag, or a tag on one line: the line rules apply.
        if !tag[gt + 1..].trim().is_empty() || !tag[..gt].contains('\n') {
            return None;
        }
        let flat = tag[..=gt].split_whitespace().collect::<Vec<_>>().join(" ");
        Some((lt, if self.opens_indent(&flat) { TagIndent::Child } else { TagIndent::Align }))
    }

    pub(crate) fn closes_indent(&self, text: &str) -> bool {
        self.indentation_rules
            .as_ref()
            .and_then(|r| r.decrease_indent_pattern.as_ref())
            .is_some_and(|r| r.is_match(text))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markup_indents_after_an_open_start_tag() {
        let xml = LanguageConfig::default().indentation_rules(IndentationRules::markup(false));
        for opens in ["<LinearLayout>", "  <a x=\"1\">", "<b>text</b><c>"] {
            assert!(xml.opens_indent(opens), "{opens}");
        }
        for stays in ["<a/>", "<a x=\"1\" />", "</a>", "<a>t</a>", "<!-- c -->", "<?xml version=\"1.0\"?>", "text", "  x=\"1\">"] {
            assert!(!xml.opens_indent(stays), "{stays}");
        }
        assert!(xml.closes_indent("  </a>"));
        assert!(!xml.closes_indent("<a>"));
        let html = LanguageConfig::default().indentation_rules(IndentationRules::markup(true));
        assert!(html.opens_indent("<div class=\"a\">"));
        assert!(html.opens_indent("<head>"));
        for stays in ["<br>", "<META charset=\"utf-8\">", "<img src=\"a\">", "<p>hi<br>", "<a/>"] {
            assert!(!html.opens_indent(stays), "{stays}");
        }
        // Enter between a start tag and an end tag splits them.
        assert!(xml.splits_on_enter("  <a x=\"1\">", "</a>"));
        assert!(!xml.splits_on_enter("  <a>t", "</a>"));
        assert!(!xml.splits_on_enter("  <a> ", "</a>"));
        assert!(!xml.splits_on_enter("  <a>", " </a>"));
        assert!(!html.splits_on_enter("<p><br>", "</p>"));
        assert!(!LanguageConfig::default().splits_on_enter("<a>", "</a>"));
        // A start tag spanning lines anchors Enter to the tag's `<`.
        assert_eq!(xml.markup_enter_anchor("x\n  <a"), Some((4, TagIndent::Attribute)));
        assert_eq!(xml.markup_enter_anchor("<a\n b=\"1\">"), Some((0, TagIndent::Child)));
        assert_eq!(xml.markup_enter_anchor("<a\n b=\"1\"/>"), Some((0, TagIndent::Align)));
        assert_eq!(html.markup_enter_anchor("<br\n class=\"x\">"), Some((0, TagIndent::Align)));
        assert_eq!(xml.markup_enter_anchor("<a b=\"1\">"), None);
        assert_eq!(xml.markup_enter_anchor("<a\n b=\"1\">t"), None);
        assert_eq!(xml.markup_enter_anchor("</a"), None);
        assert_eq!(xml.markup_enter_anchor("<!-- <a\n -->"), None);
        assert_eq!(LanguageConfig::default().markup_enter_anchor("<a"), None);
    }
}
