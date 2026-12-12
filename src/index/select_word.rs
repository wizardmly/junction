//! Extend Selection (Ctrl+W) as IntelliJ's `SelectWordHandler`, shared by
//! the languages that follow it ([super::kotlin_selection],
//! [super::java_selection]): a PSI-shaped tree ([Psi]) built from the
//! tree-sitter tree, the walk up from the element at the caret
//! ([extend_with]) that takes, from the first element with one, the
//! smallest range around the selection that the language's selectioners
//! give, and the platform's helpers (whole lines, words, comment text).

use std::ops::Range;

/// The file node.
pub(super) const ROOT: usize = 0;

#[derive(Debug)]
pub(super) struct N<K> {
    pub(super) kind: K,
    pub(super) range: Range<usize>,
    /// The tree-sitter kind, or the token's text.
    pub(super) ts: &'static str,
    pub(super) parent: usize,
    pub(super) children: Vec<usize>,
}

/// An element: a node, or whitespace between a node's children.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum El {
    Node(usize),
    Ws { start: usize, end: usize, parent: usize },
}

pub(super) struct Psi<'t, K> {
    pub(super) text: &'t str,
    pub(super) nodes: Vec<N<K>>,
    /// Where tokens start and end: the highlighter's lexeme boundaries.
    pub(super) lexemes: Vec<usize>,
}

/// The next larger selection around `sel`, the caret staying at `caret`;
/// none when the whole text is selected. `candidates` gives every
/// selectioner's ranges at an element.
pub(super) fn extend_with<K: Copy + PartialEq>(psi: &Psi<K>, sel: Range<usize>, caret: usize, candidates: impl Fn(&Psi<K>, El, usize) -> Vec<Range<usize>>) -> Option<Range<usize>> {
    let text = psi.text;
    let mut caret = adjust_caret(text, caret, &sel);
    let at = if caret > 0 && caret == text.len() { caret - 1 } else { caret };
    let mut el = psi.element_at(at);
    if psi.is_ws(el) && caret > 0 {
        let before = psi.element_at(caret - 1);
        if !psi.is_ws(before) {
            el = before;
        }
    }
    if !(psi.is_ws(el) && can_whitespace_expand(text, psi.range(el), caret, &sel)) {
        while psi.is_blank(el) {
            while psi.next_sibling(el).is_none() {
                if el == El::Node(ROOT) {
                    // IntelliJ falls back to the plain editor action, which
                    // ends at the whole file.
                    return (sel != (0..text.len())).then_some(0..text.len());
                }
                el = El::Node(psi.parent(el)?);
            }
            el = psi.next_sibling(el)?;
            caret = psi.range(el).start;
        }
    }
    let mut best = 0..text.len();
    let mut cur = Some(el);
    while let Some(e) = cur.filter(|e| *e != El::Node(ROOT)) {
        let mut stop = false;
        for r in candidates(psi, e, caret) {
            if r.start <= sel.start && sel.end <= r.end && r != sel && best.start <= r.start && r.end <= best.end {
                best = r;
                stop = true;
            }
        }
        if stop {
            break;
        }
        cur = psi.parent(e).map(El::Node);
    }
    (best != sel).then_some(best)
}

/// `SelectWordHandler.adjustCaretOffset`: a caret just after a word, or
/// at the end of a selection, counts as on its last character.
pub(super) fn adjust_caret(text: &str, caret: usize, sel: &Range<usize>) -> usize {
    if caret == 0 {
        return 0;
    }
    let prev = text[..caret].chars().next_back().unwrap_or(' ');
    let back = caret - prev.len_utf8();
    let next = text[caret..].chars().next();
    if next.is_some_and(|c| !is_ident(c)) && is_ident(prev) {
        return back;
    }
    if next.is_none_or(char::is_whitespace) && !prev.is_whitespace() {
        return back;
    }
    if sel.end == caret && sel.start < caret {
        return back;
    }
    caret
}

/// Java's `isJavaIdentifierPart`, near enough.
pub(super) fn is_ident(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '$'
}

pub(super) fn is_space_or_tab(b: u8) -> bool {
    b == b' ' || b == b'\t'
}

/// `SelectWordUtil.canWhiteSpaceBeExpanded` (with the advanced setting
/// "editor.selection.expand-whitespaces" on): a caret or selection in
/// whitespace next to spaces selects the spaces first.
pub(super) fn can_whitespace_expand(text: &str, ws: Range<usize>, caret: usize, sel: &Range<usize>) -> bool {
    let has_sel = !sel.is_empty();
    if has_sel && !(ws.start <= sel.start && sel.end <= ws.end) {
        return false;
    }
    let b = text.as_bytes();
    let before = |at: usize| (at > ws.start && at <= ws.end).then(|| b[at - 1]);
    let after = |at: usize| (at >= ws.start && at < ws.end).then(|| b[at]);
    let start = if has_sel { sel.start } else { caret };
    if before(start).is_some_and(is_space_or_tab) {
        return true;
    }
    let end = if has_sel { sel.end } else { caret };
    if after(end).is_some_and(is_space_or_tab) {
        return true;
    }
    before(end).is_some_and(is_space_or_tab) && after(end).is_some_and(|c| c.is_ascii_whitespace())
}

impl<'t, K: Copy + PartialEq> Psi<'t, K> {
    /// A tree with just the file node.
    pub(super) fn new(text: &'t str, file: K) -> Self {
        let mut psi = Psi { text, nodes: Vec::new(), lexemes: Vec::new() };
        psi.push(file, 0..text.len(), "file", usize::MAX);
        psi
    }

    /// Adds a node as `parent`'s last child.
    pub(super) fn push(&mut self, kind: K, range: Range<usize>, ts: &'static str, parent: usize) -> usize {
        let i = self.nodes.len();
        self.nodes.push(N { kind, range, ts, parent, children: Vec::new() });
        if parent != usize::MAX {
            self.nodes[parent].children.push(i);
        }
        i
    }

    /// A lexeme from `r.start` to `r.end`.
    pub(super) fn lexeme(&mut self, r: Range<usize>) {
        self.lexemes.push(r.start);
        self.lexemes.push(r.end);
    }

    /// Sorts the lexeme boundaries, once the tree is built.
    pub(super) fn finish(&mut self) {
        self.lexemes.sort_unstable();
        self.lexemes.dedup();
    }

    pub(super) fn range(&self, e: El) -> Range<usize> {
        match e {
            El::Node(i) => self.nodes[i].range.clone(),
            El::Ws { start, end, .. } => start..end,
        }
    }

    pub(super) fn parent(&self, e: El) -> Option<usize> {
        match e {
            El::Node(i) => Some(self.nodes[i].parent).filter(|&p| p != usize::MAX),
            El::Ws { parent, .. } => Some(parent),
        }
    }

    pub(super) fn kind(&self, e: El) -> Option<K> {
        match e {
            El::Node(i) => Some(self.nodes[i].kind),
            El::Ws { .. } => None,
        }
    }

    pub(super) fn is_ws(&self, e: El) -> bool {
        matches!(e, El::Ws { .. })
    }

    /// Whitespace, or an element of nothing but spaces.
    pub(super) fn is_blank(&self, e: El) -> bool {
        self.is_ws(e) || self.text[self.range(e)].trim().is_empty()
    }

    /// The deepest element at `at`.
    pub(super) fn element_at(&self, at: usize) -> El {
        let mut i = ROOT;
        'down: loop {
            for &c in &self.nodes[i].children {
                let r = &self.nodes[c].range;
                if r.start <= at && at < r.end {
                    i = c;
                    continue 'down;
                }
            }
            break;
        }
        if self.nodes[i].children.is_empty() && i != ROOT {
            return El::Node(i);
        }
        // Between children: whitespace.
        let r = self.nodes[i].range.clone();
        let start = self.nodes[i].children.iter().map(|&c| self.nodes[c].range.end).filter(|&e| e <= at).max().unwrap_or(r.start);
        let end = self.nodes[i].children.iter().map(|&c| self.nodes[c].range.start).filter(|&s| s > at).min().unwrap_or(r.end);
        if start < end {
            El::Ws { start, end, parent: i }
        } else {
            El::Node(i)
        }
    }

    /// A node's children with the whitespace between them.
    pub(super) fn siblings_of(&self, parent: usize) -> Vec<El> {
        let p = &self.nodes[parent];
        let mut out = Vec::new();
        let mut at = p.range.start;
        for &c in &p.children {
            let r = &self.nodes[c].range;
            if r.start > at {
                out.push(El::Ws { start: at, end: r.start, parent });
            }
            out.push(El::Node(c));
            at = at.max(r.end);
        }
        if p.range.end > at {
            out.push(El::Ws { start: at, end: p.range.end, parent });
        }
        out
    }

    pub(super) fn next_sibling(&self, e: El) -> Option<El> {
        let parent = self.parent(e)?;
        let sibs = self.siblings_of(parent);
        let i = sibs.iter().position(|s| *s == e)?;
        sibs.get(i + 1).copied()
    }

    /// A token (a leaf) `t`.
    pub(super) fn is_token(&self, e: El, t: &str) -> bool {
        matches!(e, El::Node(i) if self.nodes[i].children.is_empty() && self.nodes[i].ts == t)
    }

    pub(super) fn has_ancestor(&self, e: El, f: impl Fn(&N<K>) -> bool) -> bool {
        let mut p = self.parent(e);
        while let Some(i) = p {
            if f(&self.nodes[i]) {
                return true;
            }
            p = Some(self.nodes[i].parent).filter(|&p| p != usize::MAX);
        }
        false
    }

    /// `ExtendWordSelectionHandlerBase.select`.
    pub(super) fn base_select(&self, e: El, caret: usize) -> Vec<Range<usize>> {
        let text = self.text;
        let r = match e {
            El::Ws { start, end, .. } => {
                let b = text.as_bytes();
                if caret < start || caret > end {
                    return Vec::new();
                }
                let mut s = caret;
                while s > start && is_space_or_tab(b[s - 1]) {
                    s -= 1;
                }
                let mut en = caret;
                while en < end && is_space_or_tab(b[en]) {
                    en += 1;
                }
                if s == caret && en == caret {
                    return Vec::new();
                }
                s..en
            }
            El::Node(i) => self.nodes[i].range.clone(),
        };
        base_select_range(text, r)
    }

    /// `SelectWordUtil.addWordOrLexemeSelection`, without camel humps.
    pub(super) fn add_word(&self, caret: usize, out: &mut Vec<Range<usize>>) {
        let text = self.text;
        if text.is_empty() {
            return;
        }
        let mut at = caret;
        let next = text[at..].chars().next();
        let prev = text[..at].chars().next_back();
        if at == text.len() || (at > 0 && next.is_some_and(|c| !is_ident(c)) && prev.is_some_and(is_ident)) {
            at -= prev.map_or(0, char::len_utf8);
        }
        if !text[at..].chars().next().is_some_and(is_ident) {
            return;
        }
        let boundary = |o: usize| self.lexemes.binary_search(&o).is_ok();
        let mut start = at;
        while let Some(c) = text[..start].chars().next_back() {
            if !is_ident(c) || boundary(start) {
                break;
            }
            start -= c.len_utf8();
        }
        let mut end = at;
        while let Some(c) = text[end..].chars().next() {
            if !is_ident(c) || (end != start && boundary(end)) {
                break;
            }
            end += c.len_utf8();
        }
        out.push(start..end);
    }

    /// Makes `child` the last child of `parent`, which grows over it.
    pub(super) fn adopt(&mut self, parent: usize, child: usize) {
        self.nodes[child].parent = parent;
        let mut kids = std::mem::take(&mut self.nodes[parent].children);
        kids.push(child);
        kids.sort_by_key(|&c| self.nodes[c].range.start);
        self.nodes[parent].children = kids;
        let r = self.nodes[child].range.clone();
        let p = &mut self.nodes[parent].range;
        p.start = p.start.min(r.start);
        p.end = p.end.max(r.end);
    }

}

/// `ExtendWordSelectionHandlerBase.select` for a range: the whole lines
/// when it fills them, or, for one over several lines, up to the line
/// edges it's at.
pub(super) fn base_select_range(text: &str, r: Range<usize>) -> Vec<Range<usize>> {
    let ranges = expand_to_whole_line(text, r.clone(), true);
    if ranges.len() == 1 && ranges[0] == r {
        return expand_to_whole_line(text, r, false);
    }
    ranges
}

/// `ExtendWordSelectionHandlerBase.expandToWholeLine`.
pub(super) fn expand_to_whole_line(text: &str, r: Range<usize>, symmetric: bool) -> Vec<Range<usize>> {
    let mut out = Vec::new();
    if !text[r.clone()].contains('\n') {
        out.push(r.clone());
    }
    out.push(expanded_range(text, r.clone(), symmetric).unwrap_or(r));
    out
}

pub(super) fn expanded_range(text: &str, r: Range<usize>, symmetric: bool) -> Option<Range<usize>> {
    let b = text.as_bytes();
    let (mut start, mut end) = (r.start, r.end);
    // The first non-space before, the first non-space after.
    let mut i1 = start as isize - 1;
    while i1 >= 0 && is_space_or_tab(b[i1 as usize]) {
        i1 -= 1;
    }
    if end > start && b[end - 1] == b'\n' {
        end -= 1;
    }
    let mut i2 = end;
    while i2 < b.len() && is_space_or_tab(b[i2]) {
        i2 += 1;
    }
    let starts_line = i1 < 0 || b[i1 as usize] == b'\n';
    let ends_line = i2 == b.len() || b[i2] == b'\n';
    if !(starts_line || ends_line) {
        return None;
    }
    if !symmetric {
        if starts_line {
            start = (i1 + 1) as usize;
        }
        if ends_line {
            end = i2;
            if end < b.len() {
                end += 1;
            }
        }
        return Some(start..end);
    }
    if starts_line && ends_line {
        start = (i1 + 1) as usize;
        end = i2;
        if end < b.len() {
            end += 1;
        }
        return Some(start..end);
    }
    None
}

/// `ExtendWordSelectionHandlerBase.expandToWholeLinesWithBlanks`.
pub(super) fn expand_to_whole_lines_with_blanks(text: &str, r: Range<usize>) -> Vec<Range<usize>> {
    let b = text.as_bytes();
    let mut out = expand_to_whole_line(text, r.clone(), true);
    let last = out.last().cloned().unwrap_or(r);
    let (mut start, mut end) = (last.start, last.end);
    loop {
        let mut e = end;
        while e < b.len() && is_space_or_tab(b[e]) {
            e += 1;
        }
        if e >= b.len() || b[e] != b'\n' {
            break;
        }
        end = e + 1;
    }
    if end == last.end {
        while start > 0 && b[start - 1] == b'\n' {
            let mut s = start as isize - 2;
            while s >= 0 && is_space_or_tab(b[s as usize]) {
                s -= 1;
            }
            if s <= 0 || b[s as usize] != b'\n' {
                break;
            }
            start = s as usize + 1;
        }
    }
    if start != last.start || end != last.end {
        out.push(start..end);
    }
    out
}

/// `NaturalLanguageTextSelectioner` on a comment: its words, then the
/// sentence or the text in brackets or quotes around the caret.
pub(super) fn natural_language(text: &str, el: Range<usize>, caret: usize) -> Vec<Range<usize>> {
    let mut out = Vec::new();
    for extra in [&['\''][..], &['\'', '-'][..]] {
        if let Some(w) = word_range(text, caret, |c| is_ident(c) || extra.contains(&c)) {
            if !out.contains(&w) {
                out.push(w);
            }
        }
    }
    let chars: Vec<(usize, char)> = text[el.clone()].char_indices().map(|(i, c)| (el.start + i, c)).collect();
    let index_of = |o: usize| chars.iter().position(|&(b, _)| b >= o).unwrap_or(chars.len());
    let offset_of = |i: usize| chars.get(i).map_or(el.end, |&(b, _)| b);
    let mut range = None;
    let mut cur = (caret, caret);
    loop {
        let Some(next) = expand_natural(&chars, el.clone(), index_of(cur.0), index_of(cur.1)) else { break };
        let next = offset_of(next.0)..offset_of(next.1);
        if let Some(prev) = &range {
            let prev: &Range<usize> = prev;
            if prev.start <= next.start && next.end <= prev.end {
                break;
            }
        }
        out.push(next.clone());
        cur = (next.start, next.end);
        range = Some(next);
    }
    out
}

/// `SelectWordUtil.getWordSelectionRange`.
pub(super) fn word_range(text: &str, caret: usize, part: impl Fn(char) -> bool) -> Option<Range<usize>> {
    if text.is_empty() {
        return None;
    }
    let mut at = caret;
    let prev = text[..at].chars().next_back();
    if at == text.len() || (at > 0 && text[at..].chars().next().is_some_and(|c| !part(c)) && prev.is_some_and(&part)) {
        at -= prev.map_or(0, char::len_utf8);
    }
    if !text[at..].chars().next().is_some_and(&part) {
        return None;
    }
    let mut start = at;
    while let Some(c) = text[..start].chars().next_back().filter(|c| part(*c)) {
        start -= c.len_utf8();
    }
    let mut end = at;
    while let Some(c) = text[end..].chars().next().filter(|c| part(*c)) {
        end += c.len_utf8();
    }
    Some(start..end)
}

pub(super) fn is_natural(c: char) -> bool {
    c.is_whitespace() || c.is_alphanumeric() || "().,:;!?$@%\"'<>[]_".contains(c)
}

/// `NaturalLanguageTextSelectioner.expandSelection`, on the element's
/// characters (`start`, `end` and the result are indices in `chars`).
pub(super) fn expand_natural(chars: &[(usize, char)], el: Range<usize>, start: usize, end: usize) -> Option<(usize, usize)> {
    let sel_start = chars.get(start).map_or(el.end, |c| c.0);
    let sel_end = chars.get(end).map_or(el.end, |c| c.0);
    if sel_start <= el.start || sel_end >= el.end {
        return None;
    }
    let t: Vec<char> = chars.iter().map(|c| c.1).collect();
    let len = t.len();
    let sentence_end = |i: usize| matches!(t[i], '.' | '!' | '?') && (i + 1 == len || t[i + 1].is_whitespace());
    // findSentenceRange
    let mut s = start;
    while s > 0 {
        if start - s > 1000 {
            return None;
        }
        if sentence_end(s - 1) || !is_natural(t[s - 1]) {
            break;
        }
        s -= 1;
    }
    let mut e = end.max(1) - 1;
    while e < len {
        e += 1;
        if e - end > 1000 {
            return None;
        }
        if sentence_end(e - 1) {
            break;
        }
    }
    while s < e && t[s].is_whitespace() {
        s += 1;
    }
    let mut best = (s, e);
    let contains = |outer: (usize, usize), inner: (usize, usize)| outer.0 <= inner.0 && inner.1 <= outer.1;
    for (open, close) in [('"', '"'), ('(', ')'), ('<', '>'), ('[', ']')] {
        let prev = t[..start.min(len)].iter().rposition(|&c| c == open).or_else(|| (start < len && t[start] == open).then_some(start));
        let next = t[end.min(len)..].iter().position(|&c| c == close).map(|i| i + end);
        let (Some(p), Some(n)) = (prev, next) else { continue };
        if t[p + 1..start.max(p + 1)].contains(&close) || t[end..n].contains(&open) {
            continue;
        }
        let custom = if p + 1 < start || n > end { (p + 1, n) } else { (p, n + 1) };
        if contains(best, custom) {
            best = custom;
        }
    }
    // findNaturalRange
    let mut ns = start;
    while ns > 0 && is_natural(t[ns - 1]) {
        ns -= 1;
    }
    let mut ne = end;
    while ne < len && is_natural(t[ne]) {
        ne += 1;
    }
    if !contains((ns, ne), best) {
        return None;
    }
    // findParagraphRange
    let s_str: String = t.iter().collect();
    let byte_of = |ci: usize| s_str.char_indices().nth(ci).map_or(s_str.len(), |(b, _)| b);
    let char_of = |bi: usize| s_str[..bi].chars().count();
    let ps = s_str[..byte_of(start).min(s_str.len())].rfind("\n\n").map(char_of);
    let pe = s_str[byte_of(end)..].find("\n\n").map(|i| char_of(byte_of(end) + i));
    let paragraph = match (ps, pe) {
        (_, None) => (0, len),
        (Some(a), Some(b)) if a >= b => (0, len),
        (a, Some(b)) => (a.map_or(0, |a| a + 2), b),
    };
    if (best.0 == start && best.1 == end) || !contains(paragraph, best) {
        return Some(paragraph);
    }
    Some(best)
}

#[cfg(test)]
/// `<caret>`, `<selection>` and `</selection>` taken out: the text, the
/// caret and the selection.
pub(super) fn parse_case(marked: &str) -> (String, usize, Range<usize>) {
    let mut text = String::new();
    let (mut caret, mut start, mut end) = (None, None, None);
    let mut rest = marked;
    while let Some(i) = rest.find('<') {
        text.push_str(&rest[..i]);
        rest = &rest[i..];
        if let Some(r) = rest.strip_prefix("<caret>") {
            caret = Some(text.len());
            rest = r;
        } else if let Some(r) = rest.strip_prefix("<selection>") {
            start = Some(text.len());
            rest = r;
        } else if let Some(r) = rest.strip_prefix("</selection>") {
            end = Some(text.len());
            rest = r;
        } else {
            text.push('<');
            rest = &rest[1..];
        }
    }
    text.push_str(rest);
    let caret = caret.or(start).unwrap_or(0);
    (text, caret, start.unwrap_or(caret)..end.unwrap_or(caret))
}

