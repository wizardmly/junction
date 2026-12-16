//! Typing `>` and `/` in XML, as IntelliJ's XmlGtTypedHandler and
//! XmlSlashTypedHandler (with Insert closing tag on tag completion and
//! Auto-close tag on typing '</' on, their defaults):
//!
//! - `>` ending a start tag that has no end yet adds its end tag after the
//!   caret (`<LinearLayout>|</LinearLayout>`), unless an end tag already
//!   pairs with it; `>` before a start tag's own `>` steps over it.
//! - `/` after `<` completes the end tag of the innermost open tag
//!   (`</LinearLayout>`), moved to that tag's indent on a line of its own;
//!   `/` at the end of an unfinished start tag makes it `/>`; `/` before a
//!   start tag's `/>` steps over it; `/` in an empty `<a|></a>` makes it
//!   `<a/>`.
//!
//! - `=` right after the name of an attribute that has no value yet adds
//!   its quotes (`android:text="|"`), as IntelliJ's XmlEqTypedHandler with
//!   "Add quotes for attribute value on typing '='" on; a `"` typed right
//!   after them is dropped ([`drops_quote`]), so typing `="` gives the same.
//!
//! - A start tag's name and its end tag's change together while either is
//!   edited ([`linked_tag_names`]), as IntelliJ's XmlTagNameSynchronizer.
//!
//! In HTML too, where tag names match in any case, an empty element
//! (`<br>`, `<img>`…) gets no end tag and is never open, and a `<script>`
//! or `<style>` holds no tags (IntelliJ's `HtmlUtil.isSingleHtmlTag`).

use std::ops::Range;

use super::xml_brace::{XmlBraces, is_html_raw_text, is_html_void, raw_text_end, same_name};

/// What the typed character becomes: `text` in place of it, of `before`
/// bytes before the caret and `replaces` bytes after it; the caret ends
/// `caret` bytes into `text`.
#[derive(Debug, PartialEq, Eq)]
pub struct Typed {
    pub before: usize,
    pub text: String,
    pub replaces: usize,
    pub caret: usize,
}

/// Where the caret is.
#[derive(Debug, PartialEq, Eq)]
enum At {
    /// Between tags.
    Text,
    /// In a start tag begun at `start`, its name ending at `name_end`.
    StartTag { start: usize, name_end: usize, quoted: bool },
    /// In a comment, an end tag, a declaration, CDATA…
    Other,
}

fn is_name_char(c: u8) -> bool {
    !c.is_ascii_whitespace() && !matches!(c, b'>' | b'/' | b'<' | b'=' | b'"' | b'\'')
}

fn find(text: &str, from: usize, what: &str) -> Option<usize> {
    text.get(from..)?.find(what).map(|i| from + i)
}

/// The caret's place, and the start tags open there (their `<` and name).
fn context(text: &str, caret: usize, html: bool) -> (At, Vec<(usize, &str)>) {
    let b = text.as_bytes();
    let mut open: Vec<(usize, &str)> = Vec::new();
    let mut i = 0;
    while i < caret {
        if b[i] != b'<' {
            i += 1;
            continue;
        }
        let rest = &text[i..];
        let skip_to = |end: Option<usize>, len: usize| end.map(|e| e + len).filter(|&e| e <= caret);
        let construct = if rest.starts_with("<!--") {
            Some(skip_to(find(text, i + 4, "-->"), 3))
        } else if rest.starts_with("<![CDATA[") {
            Some(skip_to(find(text, i + 9, "]]>"), 3))
        } else if rest.starts_with("<?") {
            Some(skip_to(find(text, i + 2, "?>"), 2))
        } else if rest.starts_with("<!") {
            Some(skip_to(find(text, i + 2, ">"), 1))
        } else {
            None
        };
        if let Some(end) = construct {
            match end {
                Some(end) => i = end,
                None => return (At::Other, open),
            }
            continue;
        }
        if rest.starts_with("</") {
            let name_end = i + 2 + b[i + 2..].iter().take_while(|&&c| is_name_char(c)).count();
            let name = &text[i + 2..name_end];
            match b[name_end..].iter().position(|&c| c == b'>' || c == b'<').map(|p| name_end + p) {
                Some(gt) if b[gt] == b'>' && gt < caret => {
                    if let Some(k) = open.iter().rposition(|(_, n)| same_name(n, name, html)) {
                        open.truncate(k);
                    }
                    i = gt + 1;
                }
                Some(lt) if b[lt] == b'<' && lt < caret => i = lt,
                _ => return (At::Other, open),
            }
            continue;
        }
        let name_end = i + 1 + b[i + 1..].iter().take_while(|&&c| is_name_char(c)).count();
        let mut j = name_end;
        let mut quote: Option<u8> = None;
        loop {
            if j >= caret {
                if name_end == i + 1 && j == i + 1 {
                    // A bare `<` before the caret: a tag with no name yet.
                    return (At::StartTag { start: i, name_end, quoted: false }, open);
                }
                return (At::StartTag { start: i, name_end: name_end.min(caret), quoted: quote.is_some() }, open);
            }
            let c = b[j];
            match quote {
                Some(q) if c == q => quote = None,
                Some(_) => {}
                None if c == b'"' || c == b'\'' => quote = Some(c),
                None if c == b'/' && b.get(j + 1) == Some(&b'>') => {
                    if j + 1 >= caret {
                        return (At::StartTag { start: i, name_end, quoted: false }, open);
                    }
                    i = j + 2;
                    break;
                }
                None if c == b'>' => {
                    let name = &text[i + 1..name_end];
                    if !name.is_empty() && !(html && is_html_void(name)) {
                        open.push((i, name));
                    }
                    i = j + 1;
                    if html && is_html_raw_text(name) {
                        // Script or style text: no tags until its end tag.
                        i = raw_text_end(text, i, name);
                        if i >= caret {
                            return (At::Other, open);
                        }
                    }
                    break;
                }
                None if c == b'<' => {
                    i = j;
                    break;
                }
                None => {}
            }
            j += 1;
        }
    }
    (At::Text, open)
}

/// Whether the start tag the caret is in already ends after it: a `>`
/// comes before any `<`, outside quotes.
fn ends_later(text: &str, caret: usize) -> bool {
    let mut quote: Option<u8> = None;
    for &c in &text.as_bytes()[caret..] {
        match quote {
            Some(q) if c == q => quote = None,
            Some(_) => {}
            None if c == b'"' || c == b'\'' => quote = Some(c),
            None if c == b'>' => return true,
            None if c == b'<' => return false,
            None => {}
        }
    }
    false
}

fn line_indent(text: &str, at: usize) -> &str {
    let start = text[..at].rfind('\n').map_or(0, |i| i + 1);
    let line = &text[start..];
    &line[..line.len() - line.trim_start_matches([' ', '\t']).len()]
}

/// What Settings › Editor › General › Smart Keys › HTML/CSS turns on
/// (IntelliJ's `WebEditorOptions`, both on by default).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Options {
    /// "Insert closing tag on tag completion": everything `>` does.
    pub closing_tag: bool,
    /// "Auto-close tag on typing '</'": `</` completing the end tag and `/`
    /// ending an unfinished start tag (stepping over `/>` stays).
    pub auto_close: bool,
    /// "Add quotes for attribute value on typing '=' and attribute
    /// completion": `=` after an attribute's name adds `""`.
    pub attribute_quotes: bool,
    /// "Simultaneous '<tag></tag>' editing": see [`linked_tag_names`].
    pub sync_tags: bool,
    /// The text is HTML, not XML.
    pub html: bool,
}

/// A character a tag name may hold (IntelliJ's `XmlUtil.isValidTagNameChar`).
pub fn is_tag_name_char(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, ':' | '_' | '-' | '.')
}

/// The name of the tag the caret at `caret` is in the name of, and the
/// name of the tag's other side, when both read the same: a start tag's
/// end tag, an end tag's start tag. As IntelliJ's
/// `XmlTagNameSynchronizerImpl.createTagNameMarker`, the name is looked
/// for within 50 characters each way, and a second `:` ends it.
pub fn linked_tag_names(text: &str, caret: usize, html: bool) -> Option<(Range<usize>, Range<usize>)> {
    let mut start = None;
    let mut seen_colon = false;
    for (i, c) in text[..caret].char_indices().rev().take(50) {
        if c == '<' || c == '/' && text[..i].ends_with('<') {
            start = Some(i + 1);
            break;
        }
        if !is_tag_name_char(c) {
            return None;
        }
        seen_colon |= c == ':';
    }
    let start = start?;
    let mut end = None;
    for (i, c) in text[caret..].char_indices().take(50) {
        if !is_tag_name_char(c) || seen_colon && c == ':' {
            end = Some(caret + i);
            break;
        }
        seen_colon |= c == ':';
    }
    let end = end?;
    let b = text.as_bytes();
    let name_end = |from: usize| from + b[from..].iter().take_while(|&&c| is_name_char(c)).count();
    if start == end || name_end(start) != end {
        return None;
    }
    let braces = if html { XmlBraces::html(text) } else { XmlBraces::new(text) };
    let support = if text[..start].ends_with("</") {
        // An end tag: its `>` pairs with the start tag's `<`.
        let gt = end + b[end..].iter().take_while(|c| c.is_ascii_whitespace()).count();
        if b.get(gt) != Some(&b'>') {
            return None;
        }
        let lt = braces.paired_with(gt)?.start;
        lt + 1..name_end(lt + 1)
    } else {
        // A start tag: its `<` pairs with its end tag's `>`, or its `/>`.
        let gt = braces.paired_with(start - 1)?;
        if text[gt.start..].starts_with("/>") {
            return None;
        }
        let lt = text[..gt.start].rfind("</")?;
        lt + 2..name_end(lt + 2)
    };
    (text[start..end] == text[support.clone()]).then_some((start..end, support))
}

/// Whether `=` typed at `caret` ends an attribute's name in a start tag,
/// the attribute having no value yet (IntelliJ's `XmlAttribute` with no
/// value element): not the tag's own name, not in a value, not an HTML
/// unquoted value (`a=b|`).
fn ends_attribute_name(text: &str, caret: usize, html: bool) -> bool {
    let b = text.as_bytes();
    let (At::StartTag { start, name_end, quoted: false }, _) = context(text, caret, html) else { return false };
    let name_start = caret - b[..caret].iter().rev().take_while(|&&c| is_name_char(c)).count();
    if name_start == caret || name_start <= start + 1 || name_start < name_end {
        return false;
    }
    let before = text[..name_start].trim_end_matches(|c: char| c.is_ascii_whitespace());
    if before.ends_with('=') {
        return false;
    }
    let rest = &b[caret..];
    let name_rest = rest.iter().take_while(|&&c| is_name_char(c)).count();
    let value_follows = rest[name_rest..].iter().find(|c| !c.is_ascii_whitespace()) == Some(&b'=');
    !value_follows
}

/// Whether a `"` typed at `caret` is dropped: the caret is still where `=`
/// left it between the quotes it added (`inserted_at`), as IntelliJ's
/// XmlEqTypedHandler stops a quote typed there.
pub fn drops_quote(before: Option<char>, after: Option<char>, caret: usize, typed: &str, inserted_at: Option<usize>) -> bool {
    typed == "\"" && inserted_at == Some(caret) && before == Some('"') && after == Some('"')
}

/// The edit for `typed` typed at `caret` in an XML `text`, if IntelliJ
/// makes one.
pub fn typed(text: &str, caret: usize, typed: &str, options: Options) -> Option<Typed> {
    let b = text.as_bytes();
    let simple = |text: &str, replaces: usize, caret: usize| Some(Typed { before: 0, text: text.to_owned(), replaces, caret });
    match typed {
        ">" => {
            if !options.closing_tag {
                return None;
            }
            if text[..caret].ends_with("/>") && b.get(caret).is_some_and(|c| c.is_ascii_whitespace()) {
                // Right after an empty element's end: nothing more.
                if let (At::Text, _) = context(text, caret, options.html) {
                    return simple("", 0, 0);
                }
            }
            let (At::StartTag { start, name_end, quoted: false }, _) = context(text, caret, options.html) else { return None };
            if b.get(caret) == Some(&b'>') {
                // Over the tag's own `>`.
                return simple(">", 1, 1);
            }
            if caret > 0 && b[caret - 1] == b'/' {
                return None;
            }
            let name = &text[start + 1..name_end.min(caret)];
            if name.is_empty() || ends_later(text, caret) || options.html && is_html_void(name) {
                return None;
            }
            let mut after = String::with_capacity(text.len() + 1);
            after.push_str(&text[..caret]);
            after.push('>');
            after.push_str(&text[caret..]);
            let braces = if options.html { XmlBraces::html(&after) } else { XmlBraces::new(&after) };
            if braces.is_paired(start) {
                return None;
            }
            Some(Typed { before: 0, text: format!("></{name}>"), replaces: 0, caret: 1 })
        }
        "/" => {
            if caret > 0 && b[caret - 1] == b'<' {
                // `</`: the innermost open tag's end.
                if !options.auto_close {
                    return None;
                }
                let (At::StartTag { start, .. }, open) = context(text, caret, options.html) else { return None };
                if start != caret - 1 || b.get(caret).is_some_and(|&c| is_name_char(c)) {
                    return None;
                }
                let &(tag, name) = open.last()?;
                let line_start = text[..start].rfind('\n').map_or(0, |i| i + 1);
                let own_line = text[line_start..start].trim().is_empty();
                let (before, indent) = if own_line { (caret - line_start, line_indent(text, tag)) } else { (1, "") };
                let text = format!("{indent}</{name}>");
                let caret = text.len();
                return Some(Typed { before, text, replaces: 0, caret });
            }
            let (At::StartTag { start, name_end, quoted: false }, _) = context(text, caret, options.html) else { return None };
            if name_end == start + 1 {
                return None;
            }
            if text[caret..].starts_with("/>") {
                // Over the tag's own `/>`.
                return simple("/", 1, 1);
            }
            if b.get(caret) == Some(&b'>') {
                // `<a|></a>`: an empty element becomes `<a/>`.
                let name = &text[start + 1..name_end];
                let end = format!("</{name}");
                let rest = &text[caret + 1..];
                if let Some(after) = rest.strip_prefix(end.as_str()) {
                    let blanks = after.len() - after.trim_start().len();
                    if after[blanks..].starts_with('>') {
                        return simple("/>", 1 + end.len() + blanks + 1, 1);
                    }
                }
                return None;
            }
            if !options.auto_close || caret < name_end || !b.get(caret).is_none_or(|c| c.is_ascii_whitespace() || *c == b'<') || ends_later(text, caret) {
                return None;
            }
            simple("/>", 0, 1)
        }
        "=" => {
            if !options.attribute_quotes || !ends_attribute_name(text, caret, options.html) {
                return None;
            }
            simple("=\"\"", 0, 2)
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `|` marks the caret; the text after typing `c` there, `|` at the
    /// caret again.
    fn type_in(text: &str, c: &str) -> String {
        type_with(text, c, Options { closing_tag: true, auto_close: true, attribute_quotes: true, sync_tags: true, html: false })
    }


    fn type_with(text: &str, c: &str, options: Options) -> String {
        let caret = text.find('|').unwrap();
        let text = text.replacen('|', "", 1);
        let edit = typed(&text, caret, c, options).unwrap_or(Typed { before: 0, text: c.to_owned(), replaces: 0, caret: c.len() });
        let start = caret - edit.before;
        format!("{}{}|{}{}", &text[..start], &edit.text[..edit.caret], &edit.text[edit.caret..], &text[caret + edit.replaces..])
    }

    fn type_html(text: &str, c: &str) -> String {
        type_with(text, c, Options { closing_tag: true, auto_close: true, attribute_quotes: true, sync_tags: true, html: true })
    }

    #[test]
    fn html_skips_empty_elements_and_scripts() {
        assert_eq!(type_html("<div|", ">"), "<div>|</div>");
        // Empty elements get no end tag, in any case, and are never open.
        assert_eq!(type_html("<p><br|", ">"), "<p><br>|");
        assert_eq!(type_html("<p><IMG src=\"a\"|", ">"), "<p><IMG src=\"a\">|");
        assert_eq!(type_html("<ul>\n  <li><br><input>x\n  <|", "/"), "<ul>\n  <li><br><input>x\n  </li>|");
        // End tags close start tags of any case.
        assert_eq!(type_html("<UL><li>a</LI><|", "/"), "<UL><li>a</LI></UL>|");
        assert_eq!(type_html("<div|</DIV>", ">"), "<div>|</DIV>");
        // A script's or style's text holds no tags.
        assert_eq!(type_html("<script>if (a <b|", ">"), "<script>if (a <b>|");
        assert_eq!(type_html("<div><script>x = '<p>';</script><|", "/"), "<div><script>x = '<p>';</script></div>|");
        // In XML, `<br>` is an ordinary start tag.
        assert_eq!(type_in("<br|", ">"), "<br>|</br>");
    }

    #[test]
    fn gt_closes_a_new_start_tag() {
        assert_eq!(type_in("<a>\n  <b x=\"1\"|\n</a>", ">"), "<a>\n  <b x=\"1\">|</b>\n</a>");
        assert_eq!(type_in("<LinearLayout|", ">"), "<LinearLayout>|</LinearLayout>");
        // Caret in the name: the name up to it.
        assert_eq!(type_in("<Linear|Layout", ">"), "<Linear>|</Linear>Layout");
    }

    #[test]
    fn gt_leaves_closed_tags_quotes_and_comments_alone() {
        assert_eq!(type_in("<a|</a>", ">"), "<a>|</a>");
        assert_eq!(type_in("<a x=\"|\"/>", ">"), "<a x=\">|\"/>");
        assert_eq!(type_in("<!-- <a| -->", ">"), "<!-- <a>| -->");
        assert_eq!(type_in("<a/|", ">"), "<a/>|");
        assert_eq!(type_in("<|", ">"), "<>|");
        // A `>` already there is stepped over.
        assert_eq!(type_in("<a x=\"1\"|>", ">"), "<a x=\"1\">|");
        assert_eq!(type_in("<a/|>", ">"), "<a/>|");
        // The tag ends further on.
        assert_eq!(type_in("<a | x=\"1\">", ">"), "<a >| x=\"1\">");
    }

    #[test]
    fn slash_completes_the_end_tag() {
        assert_eq!(type_in("<a>\n  <b>text<|", "/"), "<a>\n  <b>text</b>|");
        assert_eq!(type_in("<a>\n  <b/>\n  <|", "/"), "<a>\n  <b/>\n</a>|");
        assert_eq!(type_in("<a>\n  <b></b>\n<|\n", "/"), "<a>\n  <b></b>\n</a>|\n");
        // Nothing open, or a name already there.
        assert_eq!(type_in("<a/><|", "/"), "<a/></|");
        assert_eq!(type_in("<a><|a>", "/"), "<a></|a>");
    }

    #[test]
    fn slash_ends_an_empty_tag() {
        assert_eq!(type_in("<a x=\"1\" |\n<b/>", "/"), "<a x=\"1\" /|>\n<b/>");
        assert_eq!(type_in("<a x=\"1\"|", "/"), "<a x=\"1\"/|>");
        assert_eq!(type_in("<a |/>", "/"), "<a /|>");
        assert_eq!(type_in("<a|></a>", "/"), "<a/|>");
        // In a value or a name, or the tag goes on: only the slash.
        assert_eq!(type_in("<a x=\"|\">", "/"), "<a x=\"/|\">");
        assert_eq!(type_in("<a | x=\"1\">", "/"), "<a /| x=\"1\">");
    }

    #[test]
    fn smart_keys_turn_the_handlers_off() {
        let no_closing = Options { closing_tag: false, auto_close: true, attribute_quotes: true, sync_tags: true, html: false };
        assert_eq!(type_with("<a|", ">", no_closing), "<a>|");
        assert_eq!(type_with("<a|>", ">", no_closing), "<a>|>");
        assert_eq!(type_with("<a>\n<|", "/", no_closing), "<a>\n</a>|");
        let no_auto_close = Options { closing_tag: true, auto_close: false, attribute_quotes: true, sync_tags: true, html: false };
        assert_eq!(type_with("<a>\n<|", "/", no_auto_close), "<a>\n</|");
        assert_eq!(type_with("<a x=\"1\"|", "/", no_auto_close), "<a x=\"1\"/|");
        // IntelliJ's beforeCharTyped still steps over `/>`.
        assert_eq!(type_with("<a |/>", "/", no_auto_close), "<a /|>");
        assert_eq!(type_with("<a|", ">", no_auto_close), "<a>|</a>");
    }

    #[test]
    fn equals_after_an_attribute_name_adds_quotes() {
        // XmlEqTypedHandler: an attribute with no value yet.
        assert_eq!(type_in("<TextView android:text|", "="), "<TextView android:text=\"|\"");
        assert_eq!(type_in("<TextView\n    android:text|\n    android:id=\"@+id/a\" />", "="), "<TextView\n    android:text=\"|\"\n    android:id=\"@+id/a\" />");
        assert_eq!(type_in("<a x=\"1\" y|>", "="), "<a x=\"1\" y=\"|\">");
        assert_eq!(type_in("<a x|/>", "="), "<a x=\"|\"/>");
        assert_eq!(type_html("<div class|>", "="), "<div class=\"|\">");
        // The tag's own name, a value, text, a comment, an attribute that
        // has a value, an HTML unquoted value: only the `=`.
        assert_eq!(type_in("<a|", "="), "<a=|");
        assert_eq!(type_in("<a x=\"y|\">", "="), "<a x=\"y=|\">");
        assert_eq!(type_in("<a x=\"1\"|>", "="), "<a x=\"1\"=|>");
        assert_eq!(type_in("<a>x|</a>", "="), "<a>x=|</a>");
        assert_eq!(type_in("<!-- <a x| -->", "="), "<!-- <a x=| -->");
        assert_eq!(type_in("<a x| =\"1\">", "="), "<a x=| =\"1\">");
        assert_eq!(type_html("<div class=a|>", "="), "<div class=a=|>");
        // Turned off.
        let off = Options { closing_tag: true, auto_close: true, attribute_quotes: false, sync_tags: true, html: false };
        assert_eq!(type_with("<a x|", "=", off), "<a x=|");
        // A quote typed right after them is dropped, once.
        assert!(drops_quote(Some('"'), Some('"'), 12, "\"", Some(12)));
        assert!(!drops_quote(Some('"'), Some('"'), 12, "\"", None));
        assert!(!drops_quote(Some('"'), Some('"'), 13, "\"", Some(12)));
        assert!(!drops_quote(Some('"'), Some('"'), 12, "'", Some(12)));
        assert!(!drops_quote(Some('a'), Some('"'), 12, "\"", Some(12)));
    }

    #[test]
    fn finds_a_tags_two_names() {
        let at = |text: &str, html: bool| {
            let caret = text.find('|').unwrap();
            let text = text.replacen('|', "", 1);
            linked_tag_names(&text, caret, html).map(|(a, b)| (text[a.clone()].to_owned(), a, b))
        };
        assert_eq!(at("<div|></div>", false), Some(("div".into(), 1..4, 7..10)));
        assert_eq!(at("<d|iv></div>", false), Some(("div".into(), 1..4, 7..10)));
        assert_eq!(at("<div></div|>", false), Some(("div".into(), 7..10, 1..4)));
        assert_eq!(at("<div></di|v >", false), Some(("div".into(), 7..10, 1..4)));
        // Attributes, nesting, a namespace, lines between.
        assert_eq!(
            at("<LinearLayout|\n    android:id=\"@+id/a\">\n    <LinearLayout></LinearLayout>\n</LinearLayout>", false).map(|(n, _, b)| (n, b)),
            Some(("LinearLayout".into(), 75..87))
        );
        assert_eq!(at("<a:b|></a:b>", false), Some(("a:b".into(), 1..4, 7..10)));
        assert_eq!(at("<com.example.View|></com.example.View>", false).map(|(n, ..)| n), Some("com.example.View".into()));
        // HTML pairs `<DIV>` with `</div>`, but only names that read the
        // same are linked (IntelliJ's isSupportRangeValid).
        assert_eq!(at("<div|></div>", true), Some(("div".into(), 1..4, 7..10)));
        assert_eq!(at("<DIV|></div>", true), None);
        // No other side: an empty element, an unclosed tag, names that
        // differ, an attribute, text, a comment.
        assert_eq!(at("<a|/>", false), None);
        assert_eq!(at("<a| x=\"1\" />", false), None);
        assert_eq!(at("<a|>", false), None);
        assert_eq!(at("<ab|></a>", false), None);
        assert_eq!(at("<a x|=\"1\"></a>", false), None);
        assert_eq!(at("<a>te|xt</a>", false), None);
        assert_eq!(at("<!-- <a|></a> -->", false), None);
        assert_eq!(at("<|a></a>", false), Some(("a".into(), 1..2, 5..6)));
    }
}
