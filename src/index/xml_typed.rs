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

use super::xml_brace::XmlBraces;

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
fn context(text: &str, caret: usize) -> (At, Vec<(usize, &str)>) {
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
                    if let Some(k) = open.iter().rposition(|(_, n)| *n == name) {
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
                    if name_end > i + 1 {
                        open.push((i, &text[i + 1..name_end]));
                    }
                    i = j + 1;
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
                if let (At::Text, _) = context(text, caret) {
                    return simple("", 0, 0);
                }
            }
            let (At::StartTag { start, name_end, quoted: false }, _) = context(text, caret) else { return None };
            if b.get(caret) == Some(&b'>') {
                // Over the tag's own `>`.
                return simple(">", 1, 1);
            }
            if caret > 0 && b[caret - 1] == b'/' {
                return None;
            }
            let name = &text[start + 1..name_end.min(caret)];
            if name.is_empty() || ends_later(text, caret) {
                return None;
            }
            let mut after = String::with_capacity(text.len() + 1);
            after.push_str(&text[..caret]);
            after.push('>');
            after.push_str(&text[caret..]);
            if XmlBraces::new(&after).is_paired(start) {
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
                let (At::StartTag { start, .. }, open) = context(text, caret) else { return None };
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
            let (At::StartTag { start, name_end, quoted: false }, _) = context(text, caret) else { return None };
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
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `|` marks the caret; the text after typing `c` there, `|` at the
    /// caret again.
    fn type_in(text: &str, c: &str) -> String {
        type_with(text, c, Options { closing_tag: true, auto_close: true })
    }


    fn type_with(text: &str, c: &str, options: Options) -> String {
        let caret = text.find('|').unwrap();
        let text = text.replacen('|', "", 1);
        let edit = typed(&text, caret, c, options).unwrap_or(Typed { before: 0, text: c.to_owned(), replaces: 0, caret: c.len() });
        let start = caret - edit.before;
        format!("{}{}|{}{}", &text[..start], &edit.text[..edit.caret], &edit.text[edit.caret..], &text[caret + edit.replaces..])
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
        let no_closing = Options { closing_tag: false, auto_close: true };
        assert_eq!(type_with("<a|", ">", no_closing), "<a>|");
        assert_eq!(type_with("<a|>", ">", no_closing), "<a>|>");
        assert_eq!(type_with("<a>\n<|", "/", no_closing), "<a>\n</a>|");
        let no_auto_close = Options { closing_tag: true, auto_close: false };
        assert_eq!(type_with("<a>\n<|", "/", no_auto_close), "<a>\n</|");
        assert_eq!(type_with("<a x=\"1\"|", "/", no_auto_close), "<a x=\"1\"/|");
        // IntelliJ's beforeCharTyped still steps over `/>`.
        assert_eq!(type_with("<a |/>", "/", no_auto_close), "<a /|>");
        assert_eq!(type_with("<a|", ">", no_auto_close), "<a>|</a>");
    }
}
