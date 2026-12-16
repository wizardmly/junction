//! Matching braces in XML, as IntelliJ's XmlBraceMatcher: a start tag's
//! `<` pairs with its `/>`, or with the `>` that ends its end tag (tag names
//! matched strictly); an attribute value's opening quote with its closing
//! one; `<![CDATA[` with `]]>`. Comments, processing instructions and the
//! DOCTYPE hold none. The caret rules (which brace is meant, looking past
//! blanks, Move Caret to Matching Brace) are the same as `brace_match`'s.
//!
//! In HTML (IntelliJ's HtmlBraceMatcher) tag names match in any case, an
//! empty element (`<br>`, `<img>`…) has no end tag, and the text of a
//! `<script>` or `<style>` holds no tags.

use std::ops::Range;

#[derive(Debug)]
struct Brace {
    range: Range<usize>,
    open: bool,
    pair: Option<usize>,
}

/// The braces of an XML text, in order.
pub struct XmlBraces {
    braces: Vec<Brace>,
    /// HTML: the text of each `<script>`, between its start and end tags.
    scripts: Vec<Range<usize>>,
}

fn name_end(b: &[u8], from: usize) -> usize {
    from + b[from..]
        .iter()
        .take_while(|c| !c.is_ascii_whitespace() && !matches!(c, b'>' | b'/' | b'<' | b'=' | b'"' | b'\''))
        .count()
}

fn find(text: &str, from: usize, what: &str) -> Option<usize> {
    text.get(from..)?.find(what).map(|i| from + i)
}

/// HTML's empty elements, which have no end tag (IntelliJ's
/// `BasicHtmlUtil.EMPTY_TAGS_MAP`).
pub fn is_html_void(name: &str) -> bool {
    const VOID: &[&str] =
        &["area", "base", "basefont", "br", "col", "embed", "frame", "hr", "meta", "img", "input", "isindex", "link", "param", "source", "track", "wbr"];
    VOID.iter().any(|v| v.eq_ignore_ascii_case(name))
}

/// Whether an HTML element's content is script or style text, not tags.
pub fn is_html_raw_text(name: &str) -> bool {
    name.eq_ignore_ascii_case("script") || name.eq_ignore_ascii_case("style")
}

/// Where the raw text of a `name` element begun at `from` ends: at its
/// `</name` (in any case), or at the end of the text.
pub fn raw_text_end(text: &str, from: usize, name: &str) -> usize {
    let b = text.as_bytes();
    let mut i = from;
    while let Some(p) = find(text, i, "</") {
        let end = p + 2 + name.len();
        if text.get(p + 2..end).is_some_and(|n| n.eq_ignore_ascii_case(name)) && name_end(b, end) == end {
            return p;
        }
        i = p + 2;
    }
    text.len()
}

/// Whether an end tag's name closes a start tag's.
pub fn same_name(start: &str, end: &str, html: bool) -> bool {
    if html { start.eq_ignore_ascii_case(end) } else { start == end }
}

impl XmlBraces {
    pub fn new(text: &str) -> Self {
        Self::build(text, false)
    }

    /// An HTML text's braces.
    pub fn html(text: &str) -> Self {
        Self::build(text, true)
    }

    fn build(text: &str, html: bool) -> Self {
        let b = text.as_bytes();
        let mut braces: Vec<Brace> = Vec::new();
        let mut scripts: Vec<Range<usize>> = Vec::new();
        // Open start tags: their `<` brace and name.
        let mut open_tags: Vec<(usize, &str)> = Vec::new();
        let push = |braces: &mut Vec<Brace>, range: Range<usize>, open: bool, pair: Option<usize>| {
            let at = braces.len();
            if let Some(pair) = pair {
                braces[pair].pair = Some(at);
            }
            braces.push(Brace { range, open, pair });
            at
        };
        let mut i = 0;
        while i < b.len() {
            if b[i] != b'<' {
                i += 1;
                continue;
            }
            let rest = &text[i..];
            if rest.starts_with("<!--") {
                i = find(text, i + 4, "-->").map_or(b.len(), |e| e + 3);
            } else if rest.starts_with("<![CDATA[") {
                let open = push(&mut braces, i..i + 9, true, None);
                match find(text, i + 9, "]]>") {
                    Some(end) => {
                        push(&mut braces, end..end + 3, false, Some(open));
                        i = end + 3;
                    }
                    None => i = b.len(),
                }
            } else if rest.starts_with("<?") {
                i = find(text, i + 2, "?>").map_or(b.len(), |e| e + 2);
            } else if rest.starts_with("<!") {
                i = find(text, i + 2, ">").map_or(b.len(), |e| e + 1);
            } else if rest.starts_with("</") {
                let end = name_end(b, i + 2);
                let name = &text[i + 2..end];
                let Some(gt) = b[end..].iter().position(|&c| c == b'>' || c == b'<').map(|p| end + p) else { break };
                if b[gt] == b'<' {
                    i = gt;
                    continue;
                }
                let pair = open_tags.iter().rposition(|(_, open)| same_name(open, name, html)).map(|k| {
                    let (brace, _) = open_tags[k];
                    open_tags.truncate(k);
                    brace
                });
                push(&mut braces, gt..gt + 1, false, pair);
                i = gt + 1;
            } else {
                let end = name_end(b, i + 1);
                if end == i + 1 {
                    i += 1;
                    continue;
                }
                let name = &text[i + 1..end];
                let open = push(&mut braces, i..i + 1, true, None);
                let mut j = end;
                i = loop {
                    match b.get(j) {
                        None => break b.len(),
                        Some(&quote @ (b'"' | b'\'')) => {
                            let start = push(&mut braces, j..j + 1, true, None);
                            match b[j + 1..].iter().position(|&c| c == quote) {
                                Some(p) => {
                                    push(&mut braces, j + 1 + p..j + 2 + p, false, Some(start));
                                    j += 2 + p;
                                }
                                None => break b.len(),
                            }
                        }
                        Some(b'/') if b.get(j + 1) == Some(&b'>') => {
                            push(&mut braces, j..j + 2, false, Some(open));
                            break j + 2;
                        }
                        Some(b'>') => {
                            if html && is_html_void(name) {
                                break j + 1;
                            }
                            open_tags.push((open, name));
                            if html && is_html_raw_text(name) {
                                let end = raw_text_end(text, j + 1, name);
                                if name.eq_ignore_ascii_case("script") {
                                    scripts.push(j + 1..end);
                                }
                                break end;
                            }
                            break j + 1;
                        }
                        Some(b'<') => break j,
                        Some(_) => j += 1,
                    }
                };
            }
        }
        Self { braces, scripts }
    }

    /// The text of the `<script>` the caret at `offset` is in (at either
    /// end too), in HTML.
    pub fn script_at(&self, offset: usize) -> Option<Range<usize>> {
        let i = self.scripts.partition_point(|r| r.end < offset);
        self.scripts.get(i).filter(|r| r.start <= offset).cloned()
    }

    /// The range of the brace paired with the one that starts at `at`.
    pub fn paired_with(&self, at: usize) -> Option<Range<usize>> {
        let i = self.at(at).filter(|&i| self.braces[i].range.start == at)?;
        Some(self.braces[self.braces[i].pair?].range.clone())
    }

    /// Whether an opening brace starts at `at` and has its pair.
    pub fn is_paired(&self, at: usize) -> bool {
        self.at(at).is_some_and(|i| self.braces[i].range.start == at && self.braces[i].open && self.braces[i].pair.is_some())
    }

    /// The brace token covering `at`.
    fn at(&self, at: usize) -> Option<usize> {
        let i = self.braces.partition_point(|b| b.range.end <= at);
        self.braces.get(i).filter(|b| b.range.start <= at).map(|_| i)
    }

    /// The brace meant with the caret at `offset`, in IntelliJ's order:
    /// a closing one before the caret, an opening one after it, an opening
    /// one before it, a closing one after it.
    fn context(&self, offset: usize) -> Option<usize> {
        let before = offset.checked_sub(1).and_then(|b| self.at(b));
        let after = self.at(offset);
        let paired = |i: &usize, open: bool| self.braces[*i].open == open && self.braces[*i].pair.is_some();
        before
            .filter(|i| paired(i, false))
            .or(after.filter(|i| paired(i, true)))
            .or(before.filter(|i| paired(i, true)))
            .or(after.filter(|i| paired(i, false)))
    }

    /// The two braces to highlight for the caret at `offset`, as
    /// `brace_match::Code::highlight`.
    pub fn highlight(&self, text: &str, offset: usize) -> Option<(Range<usize>, Range<usize>)> {
        let pair = |i: usize| {
            let brace = &self.braces[i];
            Some((brace.range.clone(), self.braces[brace.pair?].range.clone()))
        };
        if let Some(found) = self.context(offset) {
            return pair(found);
        }
        let b = text.as_bytes();
        if offset == 0 || offset >= b.len() {
            return None;
        }
        let blank = |c: &u8| *c == b' ' || *c == b'\t';
        let back = offset - b[..offset].iter().rev().take_while(|c| blank(c)).count();
        if (1..offset).contains(&back) {
            if let Some(found) = self.context(back) {
                return pair(found);
            }
        }
        if b[offset] != b'\n' {
            let ahead = offset + b[offset..].iter().take_while(|c| blank(c)).count();
            if ahead > offset {
                return self.context(ahead).and_then(pair);
            }
        }
        None
    }

    /// Move Caret to Matching Brace: past the closing brace of the pair at
    /// the caret, or before its opening one; else to the nearest unclosed
    /// opening brace before the caret.
    pub fn navigation_target(&self, offset: usize) -> Option<usize> {
        if let Some(i) = self.context(offset) {
            let brace = &self.braces[i];
            let pair = &self.braces[brace.pair?];
            return Some(if brace.open { pair.range.end } else { pair.range.start });
        }
        let mut unopened = 0i32;
        for brace in self.braces[..self.braces.partition_point(|b| b.range.start <= offset)].iter().rev() {
            unopened += if brace.open { -1 } else { 1 };
            if unopened < 0 {
                return Some(brace.range.start);
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `|` marks the caret; returns the highlighted braces in `«`…`»`.
    fn highlighted(text: &str) -> String {
        highlighted_with(text, XmlBraces::new)
    }

    fn highlighted_with(text: &str, braces: fn(&str) -> XmlBraces) -> String {
        let caret = text.find('|').unwrap();
        let text = text.replacen('|', "", 1);
        let Some((a, b)) = braces(&text).highlight(&text, caret) else { return text };
        let (a, b) = if a.start < b.start { (a, b) } else { (b, a) };
        format!(
            "{}«{}»{}«{}»{}",
            &text[..a.start],
            &text[a.clone()],
            &text[a.end..b.start],
            &text[b.clone()],
            &text[b.end..]
        )
    }

    #[test]
    fn pairs_a_start_tag_with_its_end_tag_or_empty_end() {
        assert_eq!(highlighted("|<a x=\"1\">t</a>"), "«<»a x=\"1\">t</a«>»");
        assert_eq!(highlighted("<a>t</a>|"), "«<»a>t</a«>»");
        assert_eq!(highlighted("<|a/>"), "«<»a«/>»");
        assert_eq!(highlighted("<a /|>"), "«<»a «/>»");
        // Nested tags of the same name pair strictly.
        assert_eq!(highlighted("|<a><a/><a></a></a>"), "«<»a><a/><a></a></a«>»");
        // A start tag's own `>` and an end tag's `</` aren't braces.
        assert_eq!(highlighted("<a>|t</a>"), "<a>t</a>");
        assert_eq!(highlighted("<a>t<|/a>"), "<a>t</a>");
    }

    #[test]
    fn html_names_match_in_any_case_past_empty_elements_and_scripts() {
        let html = |text| highlighted_with(text, XmlBraces::html);
        assert_eq!(html("|<DIV><br><img src=\"a\"></div>"), "«<»DIV><br><img src=\"a\"></div«>»");
        // An empty element pairs with nothing.
        assert_eq!(html("<p>|<br></p>"), "<p><br></p>");
        // A script's text holds no tags.
        assert_eq!(html("|<script>if (a<b) x = '</div>';</script>"), "«<»script>if (a<b) x = '</div>';</script«>»");
        assert_eq!(html("|<style>a > b {}</STYLE>"), "«<»style>a > b {}</STYLE«>»");
        // In XML, names match strictly.
        assert_eq!(highlighted("|<DIV></div>"), "<DIV></div>");
    }

    #[test]
    fn pairs_attribute_quotes_and_cdata() {
        assert_eq!(highlighted("<a x=|\"1\"/>"), "<a x=«\"»1«\"»/>");
        assert_eq!(highlighted("<a x='1'|/>"), "<a x=«'»1«'»/>");
        assert_eq!(highlighted("<a><![CDATA[x]]>|</a>"), "<a>«<![CDATA[»x«]]>»</a>");
    }

    #[test]
    fn skips_comments_declarations_and_looks_past_blanks() {
        assert_eq!(highlighted("<?xml version=\"1.0\"?>|<!-- <b> --><a/>"), "<?xml version=\"1.0\"?><!-- <b> --><a/>");
        assert_eq!(highlighted("<?xml version=\"1.0\"?>\n<a/>  |\n"), "<?xml version=\"1.0\"?>\n«<»a«/>»  \n");
        assert_eq!(highlighted("<a> |  <b/></a>"), "<a>   «<»b«/>»</a>");
    }

    #[test]
    fn move_caret_to_matching_brace() {
        let text = "<a>\n  <b x=\"1\"/>\n</a>\n";
        let braces = XmlBraces::new(text);
        let close = text.rfind('>').unwrap();
        assert_eq!(braces.navigation_target(0), Some(close + 1));
        assert_eq!(braces.navigation_target(close + 1), Some(0));
        // Between tags: the enclosing start tag.
        assert_eq!(braces.navigation_target(4), Some(0));
        // Next to an attribute value's quotes: across them.
        let one = text.find('1').unwrap();
        assert_eq!(braces.navigation_target(one), Some(one + 2));
        assert_eq!(braces.navigation_target(one + 1), Some(one - 1));
    }
}
