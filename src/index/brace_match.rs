//! Matching braces, as IntelliJ's BraceMatchingUtil and
//! BraceHighlightingHandler: which brace next to the caret is meant, where
//! its pair is, and Move Caret to Matching Brace's target (MatchBraceAction).
//! Braces in comments and strings don't count.

use std::ops::Range;

use super::lang::Lang;

/// The text with what isn't code marked.
pub struct Code<'a> {
    text: &'a [u8],
    /// Comments and string literals, in order.
    skip: Vec<Range<usize>>,
}

impl<'a> Code<'a> {
    pub fn new(text: &'a str, lang: Lang) -> Self {
        Self { text: text.as_bytes(), skip: super::nav::comments_and_strings(text, lang) }
    }

    fn is_code(&self, at: usize) -> bool {
        let i = self.skip.partition_point(|r| r.end <= at);
        !self.skip.get(i).is_some_and(|r| r.start <= at)
    }

    fn opener(&self, at: usize) -> Option<u8> {
        let close = match self.text.get(at)? {
            b'(' => b')',
            b'[' => b']',
            b'{' => b'}',
            _ => return None,
        };
        self.is_code(at).then_some(close)
    }

    fn closer(&self, at: usize) -> Option<u8> {
        let open = match self.text.get(at)? {
            b')' => b'(',
            b']' => b'[',
            b'}' => b'{',
            _ => return None,
        };
        self.is_code(at).then_some(open)
    }

    /// The brace pairing with the one at `at`.
    pub fn pair_of(&self, at: usize) -> Option<usize> {
        if let Some(close) = self.opener(at) {
            let open = self.text[at];
            let mut depth = 0usize;
            for i in at + 1..self.text.len() {
                let c = self.text[i];
                if (c == open || c == close) && self.is_code(i) {
                    if c == open {
                        depth += 1;
                    } else if depth == 0 {
                        return Some(i);
                    } else {
                        depth -= 1;
                    }
                }
            }
            None
        } else if let Some(open) = self.closer(at) {
            let close = self.text[at];
            let mut depth = 0usize;
            for i in (0..at).rev() {
                let c = self.text[i];
                if (c == open || c == close) && self.is_code(i) {
                    if c == close {
                        depth += 1;
                    } else if depth == 0 {
                        return Some(i);
                    } else {
                        depth -= 1;
                    }
                }
            }
            None
        } else {
            None
        }
    }

    /// computeHighlightingAndNavigationContext with a line caret at
    /// `offset`: the brace meant and where navigation goes (after a
    /// closing pair, before an opening one). Tried in IntelliJ's order:
    /// right brace before the caret, left brace after it, left brace
    /// before it, right brace after it.
    pub fn context(&self, offset: usize) -> Option<(usize, usize)> {
        let before = offset.checked_sub(1);
        if let Some(b) = before.filter(|&b| self.closer(b).is_some()) {
            if let Some(pair) = self.pair_of(b) {
                return Some((b, pair));
            }
        }
        if self.opener(offset).is_some() {
            if let Some(pair) = self.pair_of(offset) {
                return Some((offset, pair + 1));
            }
        }
        if let Some(b) = before.filter(|&b| self.opener(b).is_some()) {
            if let Some(pair) = self.pair_of(b) {
                return Some((b, pair + 1));
            }
        }
        if self.closer(offset).is_some() {
            if let Some(pair) = self.pair_of(offset) {
                return Some((offset, pair));
            }
        }
        None
    }

    /// The two braces to highlight for the caret at `offset`, as
    /// BraceHighlightingHandler.updateBraces: next to the caret, or past
    /// spaces and tabs before it, or after it when it isn't at a line end.
    pub fn highlight(&self, offset: usize) -> Option<(usize, usize)> {
        let pair = |(at, _): (usize, usize)| Some((at, self.pair_of(at)?));
        if let Some(found) = self.context(offset) {
            return pair(found);
        }
        if offset == 0 || offset >= self.text.len() {
            return None;
        }
        let blank = |c: &u8| *c == b' ' || *c == b'\t';
        let back = offset - self.text[..offset].iter().rev().take_while(|c| blank(c)).count();
        if (1..offset).contains(&back) {
            if let Some(found) = self.context(back) {
                return pair(found);
            }
        }
        if self.text[offset] != b'\n' {
            let ahead = offset + self.text[offset..].iter().take_while(|c| blank(c)).count();
            if ahead > offset {
                return self.context(ahead).and_then(pair);
            }
        }
        None
    }

    /// Move Caret to Matching Brace (MatchBraceAction): across the brace
    /// pair at the caret, else to the nearest unclosed opening brace before
    /// it (counting the brace at the caret, as IntelliJ's lexer iterator).
    pub fn navigation_target(&self, offset: usize) -> Option<usize> {
        if let Some((_, to)) = self.context(offset) {
            return Some(to);
        }
        let mut unopened = 0i32;
        for i in (0..=offset.min(self.text.len().saturating_sub(1))).rev() {
            if self.closer(i).is_some() {
                unopened += 1;
            } else if self.opener(i).is_some() {
                unopened -= 1;
            }
            if unopened < 0 {
                return Some(i);
            }
        }
        None
    }

    fn curly(&self, at: usize, brace: u8) -> bool {
        self.text.get(at) == Some(&brace) && self.is_code(at)
    }

    /// Move Caret to Code Block End (IntelliJ's `CodeBlockUtil` with its
    /// brace matcher, where only `{` `}` are structural): before the `}`
    /// closing the block around the caret, one block further out when the
    /// caret is already before a `}`; past the pair of a `{` right after
    /// the caret.
    pub fn block_end(&self, caret: usize) -> Option<usize> {
        if self.curly(caret, b'{') {
            return self.pair_of(caret).map(|close| close + 1);
        }
        let mut depth = 0usize;
        for i in caret..self.text.len() {
            if self.curly(i, b'}') && i != caret {
                if depth == 0 {
                    return Some(i);
                }
                depth -= 1;
            } else if self.curly(i, b'{') {
                depth += 1;
            }
        }
        None
    }

    /// Move Caret to Code Block Start: after the `{` opening the block
    /// around the caret, one block further out when the caret is already
    /// after a `{`; onto the pair of a `}` right before the caret.
    pub fn block_start(&self, caret: usize) -> Option<usize> {
        let before = caret.checked_sub(1)?;
        if self.curly(before, b'}') {
            return self.pair_of(before);
        }
        let mut depth = 0usize;
        for i in (0..=before.min(self.text.len().saturating_sub(1))).rev() {
            if self.curly(i, b'{') && i != before {
                if depth == 0 {
                    return Some(i + 1);
                }
                depth -= 1;
            } else if self.curly(i, b'}') {
                depth += 1;
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `|` marks the caret; returns the highlighted braces as `[`…`]` marks.
    fn highlighted(text: &str) -> String {
        let caret = text.find('|').unwrap();
        let text = text.replacen('|', "", 1);
        let code = Code::new(&text, Lang::Kotlin);
        let Some((a, b)) = code.highlight(caret) else { return text };
        let (a, b) = (a.min(b), a.max(b));
        format!("{}«{}»{}«{}»{}", &text[..a], &text[a..a + 1], &text[a + 1..b], &text[b..b + 1], &text[b + 1..])
    }

    #[test]
    fn picks_the_brace_next_to_the_caret_in_intellij_order() {
        assert_eq!(highlighted("f(a)|"), "f«(»a«)»");
        assert_eq!(highlighted("f|(a)"), "f«(»a«)»");
        assert_eq!(highlighted("f(|a)"), "f«(»a«)»");
        assert_eq!(highlighted("f(a|)"), "f«(»a«)»");
        // `)|(`: the closing one before the caret wins.
        assert_eq!(highlighted("(a)|(b)"), "«(»a«)»(b)");
        assert_eq!(highlighted("g(a|b)"), "g(ab)");
    }

    #[test]
    fn nests_and_skips_comments_and_strings() {
        assert_eq!(highlighted("{ f(\")\") // }\n g[1] |}"), "«{» f(\")\") // }\n g[1] «}»");
        assert_eq!(highlighted("x = \"(|\""), "x = \"(\"");
        assert_eq!(highlighted("a(b(c)d|)"), "a«(»b(c)d«)»");
    }

    #[test]
    fn looks_past_blanks() {
        assert_eq!(highlighted("fun test() { |\n}"), "fun test() «{» \n«}»");
        // Backwards first, as IntelliJ.
        assert_eq!(highlighted("if (x) |  {\n}"), "if «(»x«)»   {\n}");
        assert_eq!(highlighted("else |  {\n}"), "else   «{»\n«}»");
        // At a line's end only backwards.
        assert_eq!(highlighted("a |\n{}"), "a \n{}");
    }

    #[test]
    fn move_caret_to_matching_brace() {
        let text = "fun f() {\n    g(1, 2)\n}\n";
        let code = Code::new(text, Lang::Kotlin);
        let open = text.find('{').unwrap();
        let close = text.rfind('}').unwrap();
        // On the opening brace: after the closing one, and back.
        assert_eq!(code.navigation_target(open), Some(close + 1));
        assert_eq!(code.navigation_target(close + 1), Some(open));
        // Inside the body: the enclosing brace.
        assert_eq!(code.navigation_target(text.find("g(").unwrap()), Some(open));
        // Inside the call's parentheses: the parenthesis.
        assert_eq!(code.navigation_target(text.find("2").unwrap()), Some(text.find("g(").unwrap() + 1));
        assert_eq!(code.navigation_target(0), None);
    }

    #[test]
    fn move_caret_to_code_block_start_and_end() {
        let text = "fun f() {\n    if (x) {\n        g(\"}\")\n    }\n    h()\n}\n";
        let code = Code::new(text, Lang::Kotlin);
        let outer = text.find('{').unwrap();
        let inner = text.find("x) {").unwrap() + 3;
        let inner_close = text.find("    }").unwrap() + 4;
        let outer_close = text.rfind('}').unwrap();
        let g = text.find("g(").unwrap();
        // Inside the inner block, past the brace in the string.
        assert_eq!(code.block_end(g), Some(inner_close));
        assert_eq!(code.block_start(g), Some(inner + 1));
        // Already at the block's edge: the block around it.
        assert_eq!(code.block_end(inner_close), Some(outer_close));
        assert_eq!(code.block_start(inner + 1), Some(outer + 1));
        // Before a `{` / after a `}`: across the pair.
        assert_eq!(code.block_end(inner), Some(inner_close + 1));
        assert_eq!(code.block_start(inner_close + 1), Some(inner));
        // Outside any block.
        assert_eq!(code.block_end(outer_close + 1), None);
        assert_eq!(code.block_start(0), None);
    }
}
