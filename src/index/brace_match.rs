//! Matching braces, as IntelliJ's BraceMatchingUtil and
//! BraceHighlightingHandler: which brace next to the caret is meant, where
//! its pair is, and Move Caret to Matching Brace's target (MatchBraceAction).
//! Braces in comments and strings don't count.

use std::ops::Range;

use super::lang::Lang;

/// Which pair a brace token belongs to (IntelliJ's `BracePair`s:
/// `JavaBraceMatcher`, `KotlinPairMatcher`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    Paren,
    Bracket,
    Curly,
    /// Kotlin's `${` … `}` in a string template.
    Template,
    /// `<` … `>`: Java's and Kotlin's LT / GT tokens.
    Angle,
    /// A Javadoc comment's `{` … `}` (`DOC_INLINE_TAG_START` / `_END`).
    Doc,
}

/// A brace token: where, how long, which pair, and whether it opens.
#[derive(Clone, Copy, Debug)]
struct Brace {
    at: usize,
    len: usize,
    kind: Kind,
    open: bool,
}

impl Brace {
    fn range(&self) -> Range<usize> {
        self.at..self.at + self.len
    }
}

/// The text with what isn't code marked, and its brace tokens.
pub struct Code<'a> {
    text: &'a [u8],
    /// Comments and string literals, in order.
    skip: Vec<Range<usize>>,
    braces: Vec<Brace>,
}

impl<'a> Code<'a> {
    pub fn new(text: &'a str, lang: Lang) -> Self {
        let mut code = Self { text: text.as_bytes(), skip: super::nav::comments_and_strings(text, lang), braces: Vec::new() };
        code.braces = code.lex(lang);
        code
    }

    fn is_code(&self, at: usize) -> bool {
        let i = self.skip.partition_point(|r| r.end <= at);
        !self.skip.get(i).is_some_and(|r| r.start <= at)
    }

    /// The brace tokens, as the languages' lexers cut them: `<=` `>=`
    /// `->` `<<` `>>=` `..<` aren't LT / GT.
    fn lex(&self, lang: Lang) -> Vec<Brace> {
        let b = self.text;
        let angles = matches!(lang, Lang::Java | Lang::Kotlin);
        let at = |i: usize| b.get(i).copied().unwrap_or(0);
        let mut out = Vec::new();
        let mut holes = Vec::new();
        if lang == Lang::Kotlin {
            // A template entry's `${` ends a non-code run; its `}` starts one.
            let mut depth = 0usize;
            let mut prev: Option<&Range<usize>> = None;
            for r in &self.skip {
                // Not the text after a `$name` entry.
                let after_name = prev.is_some_and(|p| p.end > p.start && b[p.end - 1] == b'$' && b[p.end..r.start].iter().all(|c| c.is_ascii_alphanumeric() || *c == b'_'));
                if at(r.start) == b'}' && depth > 0 && !after_name {
                    holes.push(Brace { at: r.start, len: 1, kind: Kind::Template, open: false });
                    depth -= 1;
                }
                if matches!(at(r.start), b'"' | b'}') && r.end >= r.start + 2 && &b[r.end - 2..r.end] == b"${" {
                    holes.push(Brace { at: r.end - 2, len: 2, kind: Kind::Template, open: true });
                    depth += 1;
                }
                prev = Some(r);
            }
        }
        let mut holes = holes.into_iter().peekable();
        let mut i = 0;
        let mut run = 0;
        while i < b.len() {
            while holes.peek().is_some_and(|h| h.at <= i) {
                out.push(holes.next().unwrap());
            }
            // Jump over comments and strings.
            while run < self.skip.len() && self.skip[run].end <= i {
                run += 1;
            }
            if let Some(r) = self.skip.get(run).filter(|r| r.start <= i) {
                if lang == Lang::Java && r.start == i {
                    out.extend(doc_braces(b, r.clone()));
                }
                i = r.end;
                continue;
            }
            let (kind, open) = match b[i] {
                b'(' => (Kind::Paren, true),
                b')' => (Kind::Paren, false),
                b'[' => (Kind::Bracket, true),
                b']' => (Kind::Bracket, false),
                b'{' => (Kind::Curly, true),
                b'}' => (Kind::Curly, false),
                b'<' if angles && at(i + 1) != b'=' && at(i + 1) != b'<' && (i == 0 || at(i - 1) != b'<') && !(i >= 2 && &b[i - 2..i] == b"..") => (Kind::Angle, true),
                b'>' if angles && at(i + 1) != b'=' && !(at(i + 1) == b'>' && at(i + 2) == b'=') && !(at(i + 1) == b'>' && at(i + 2) == b'>' && at(i + 3) == b'=') && (i == 0 || at(i - 1) != b'-') => (Kind::Angle, false),
                _ => {
                    i += 1;
                    continue;
                }
            };
            out.push(Brace { at: i, len: 1, kind, open });
            i += 1;
        }
        out.extend(holes);
        if angles {
            // `PairedBraceAndAnglesMatcher`: an LT / GT is a brace only when
            // what lies between it and its other half could be a type.
            let angle_at: std::collections::HashSet<usize> = out.iter().filter(|t| t.kind == Kind::Angle).map(|t| t.at).collect();
            let keep: Vec<bool> = out.iter().map(|t| t.kind != Kind::Angle || self.angle_pairs(lang, t.at, t.open, &angle_at)).collect();
            let mut keep = keep.into_iter();
            out.retain(|_| keep.next().unwrap_or(true));
        }
        out
    }

    /// `PairedBraceAndAnglesMatcher.isBrace`: from the angle at `at`,
    /// walking the tokens away from it (forwards from a `<`), whether its
    /// other half comes before a token a type can't hold (the Java and
    /// Kotlin matchers' token sets). Nested angles count.
    fn angle_pairs(&self, lang: Lang, at: usize, open: bool, angles: &std::collections::HashSet<usize>) -> bool {
        let b = self.text;
        let ident = |c: u8| c.is_ascii_alphanumeric() || c == b'_' || c == b'$' || c >= 0x80;
        let mut paired = 1usize;
        // The token boundaries, walked one token at a time: `i` is the
        // next byte forwards, or one past the next byte backwards.
        let mut i = if open { at + 1 } else { at };
        loop {
            let c = if open {
                match b.get(i) {
                    Some(&c) => c,
                    None => return false,
                }
            } else {
                if i == 0 {
                    return false;
                }
                b[i - 1]
            };
            let pos = if open { i } else { i - 1 };
            // Comments are allowed, strings and characters aren't.
            let run = self.skip.partition_point(|r| r.end <= pos);
            if let Some(r) = self.skip.get(run).filter(|r| r.start <= pos) {
                if !(b[r.start..].starts_with(b"//") || b[r.start..].starts_with(b"/*")) {
                    return false;
                }
                i = if open { r.end } else { r.start };
                continue;
            }
            if c.is_ascii_whitespace() {
                i = if open { i + 1 } else { i - 1 };
                continue;
            }
            if angles.contains(&pos) {
                if (c == b'<') == open {
                    paired += 1;
                } else {
                    paired -= 1;
                    if paired == 0 {
                        return true;
                    }
                }
                i = if open { i + 1 } else { i - 1 };
                continue;
            }
            if ident(c) || (lang == Lang::Kotlin && c == b'`') {
                // The whole word (or `quoted` name), then what it is.
                let (start, end) = if c == b'`' {
                    let (s, e) = if open {
                        (pos, b[pos + 1..].iter().position(|&c| c == b'`' || c == b'\n').map_or(b.len(), |n| pos + 2 + n))
                    } else {
                        (b[..pos].iter().rposition(|&c| c == b'`' || c == b'\n').unwrap_or(0), pos + 1)
                    };
                    (s, e)
                } else {
                    let mut s = pos;
                    while s > 0 && ident(b[s - 1]) {
                        s -= 1;
                    }
                    let mut e = pos + 1;
                    while e < b.len() && ident(b[e]) {
                        e += 1;
                    }
                    (s, e)
                };
                let word = &b[start..end];
                if c != b'`' && (word[0].is_ascii_digit() || !type_word(lang, word)) {
                    return false;
                }
                i = if open { end } else { start };
                continue;
            }
            let around = |d: isize| b.get(pos.wrapping_add_signed(d)).copied().unwrap_or(0);
            let ok = match (lang, c) {
                (_, b',' | b'@' | b'[' | b']') => true,
                (Lang::Java, b'?') => true,
                // `::` or a lone `:`.
                (Lang::Kotlin, b'*' | b'(' | b')' | b':') => true,
                // A `.`, but not `..` or `?.`.
                (Lang::Kotlin, b'.') => around(1) != b'.' && !matches!(around(-1), b'.' | b'?'),
                _ => false,
            };
            if !ok {
                return false;
            }
            i = if open { i + 1 } else { i - 1 };
        }
    }

}

/// Whether a word can stand in a type argument list: a name, or one of
/// the keywords the language's matcher lets in (Java's `extends` /
/// `super`, Kotlin's `in` / `class`; Kotlin's soft keywords are names).
fn type_word(lang: Lang, word: &[u8]) -> bool {
    const JAVA: &[&str] = &[
        "abstract", "assert", "boolean", "break", "byte", "case", "catch", "char", "class", "const", "continue", "default", "do", "double", "else", "enum", "final", "finally", "float", "for", "goto", "if", "implements", "import", "instanceof", "int", "interface", "long", "native", "new", "package", "private", "protected", "public", "return", "short", "static", "strictfp", "switch", "synchronized", "this", "throw", "throws", "transient", "try", "void", "volatile", "while", "true", "false", "null",
    ];
    const KOTLIN: &[&str] = &[
        "as", "break", "continue", "do", "else", "false", "for", "fun", "if", "interface", "is", "null", "object", "package", "return", "super", "this", "throw", "true", "try", "typealias", "typeof", "val", "var", "when", "while",
    ];
    let keywords = if lang == Lang::Java { JAVA } else { KOTLIN };
    !keywords.iter().any(|k| k.as_bytes() == word)
}

/// The `{` `}` tokens of a Javadoc comment at `range` (none for other
/// comments and strings), as `_JavaDocLexer.flex` cuts them: every `{` and
/// `}` of its text, except that the text of `{@code …}` and `{@literal …}`
/// keeps its balanced braces.
fn doc_braces(b: &[u8], range: Range<usize>) -> Vec<Brace> {
    let mut out = Vec::new();
    let text = &b[range.clone()];
    if !text.starts_with(b"/**") || text == b"/**/" {
        return out;
    }
    let end = if text.ends_with(b"*/") { range.end - 2 } else { range.end };
    // Inside a literal tag's text: how many of its own `{` are open.
    let mut literal: Option<usize> = None;
    let mut i = range.start + 3;
    while i < end {
        match (b[i], literal) {
            (b'{', Some(depth)) => literal = Some(depth + 1),
            (b'}', Some(depth)) if depth > 0 => literal = Some(depth - 1),
            (b'{', None) => {
                out.push(Brace { at: i, len: 1, kind: Kind::Doc, open: true });
                let tag = &b[i + 1..end];
                let name = ["@code", "@literal"].into_iter().find(|n| tag.starts_with(n.as_bytes()));
                if let Some(name) = name {
                    if !tag.get(name.len()).is_some_and(|c| c.is_ascii_alphanumeric()) {
                        literal = Some(0);
                        i += 1 + name.len();
                        continue;
                    }
                }
            }
            (b'}', _) => {
                out.push(Brace { at: i, len: 1, kind: Kind::Doc, open: false });
                literal = None;
            }
            _ => {}
        }
        i += 1;
    }
    out
}

impl<'a> Code<'a> {
    /// The brace token covering `offset`.
    fn token_at(&self, offset: usize) -> Option<usize> {
        let i = self.braces.partition_point(|t| t.at + t.len <= offset);
        self.braces.get(i).filter(|t| t.at <= offset).map(|_| i)
    }

    /// `BraceMatchingUtil.MatchBraceContext.doBraceMatch` (non-strict):
    /// every kind of brace on one stack; a closing brace of another kind
    /// is skipped unless its pair is on the stack, which is then popped
    /// down to it. Where the search stopped (`None` at the file's end) and
    /// whether that is the pair.
    fn match_brace(&self, t: usize) -> (Option<usize>, bool) {
        let forward = self.braces[t].open;
        let mut stack = vec![self.braces[t].kind];
        let mut i = t;
        loop {
            if forward {
                i += 1;
                if i >= self.braces.len() {
                    return (None, false);
                }
            } else if i == 0 {
                return (None, false);
            } else {
                i -= 1;
            }
            let tok = self.braces[i];
            if tok.open == forward {
                stack.push(tok.kind);
                continue;
            }
            let Some(mut top) = stack.pop() else { return (Some(i), false) };
            if stack.contains(&tok.kind) {
                while top != tok.kind {
                    let Some(next) = stack.pop() else { break };
                    top = next;
                }
            } else if top != tok.kind {
                // A stray closing brace of another kind.
                stack.push(top);
                continue;
            }
            if top != tok.kind {
                return (Some(i), false);
            }
            if stack.is_empty() {
                return (Some(i), true);
            }
        }
    }

    /// The brace pairing with the one starting at `at`.
    pub fn pair_of(&self, at: usize) -> Option<usize> {
        let t = self.token_at(at).filter(|&t| self.braces[t].at == at)?;
        match self.match_brace(t) {
            (Some(p), true) => Some(self.braces[p].at),
            _ => None,
        }
    }

    /// `computeHighlightingAndNavigationContext` with a line caret at
    /// `offset`: the brace token meant, where navigation goes (after a
    /// closing pair, before an opening one), and whether the caret is
    /// after or inside the brace. Tried in IntelliJ's order: right brace
    /// before the caret, left brace at it, left brace before it, right
    /// brace at it; only braces that have their pair.
    fn context(&self, offset: usize) -> Option<(usize, usize, bool)> {
        let here = self.token_at(offset);
        let inside = here.is_some_and(|t| self.braces[t].at < offset);
        let before = if offset > 0 && !inside { self.token_at(offset - 1) } else { None };
        let pair = |t: usize| match self.match_brace(t) {
            (Some(p), true) => Some(self.braces[p]),
            _ => None,
        };
        let open = |t: &usize| self.braces[*t].open;
        if let Some(t) = before.filter(|t| !open(t)) {
            if let Some(p) = pair(t) {
                return Some((t, p.at, true));
            }
        }
        if let Some(t) = here.filter(open) {
            if let Some(p) = pair(t) {
                return Some((t, p.at + p.len, inside));
            }
        }
        if let Some(t) = before.filter(open) {
            if let Some(p) = pair(t) {
                return Some((t, p.at + p.len, true));
            }
        }
        if let Some(t) = here.filter(|t| !open(t)) {
            if let Some(p) = pair(t) {
                return Some((t, p.at, inside));
            }
        }
        None
    }

    /// The braces to highlight for the caret at `offset` and whether each
    /// is matched, as BraceHighlightingHandler.updateBraces: next to the
    /// caret, or past spaces and tabs before it, or after it when it isn't
    /// at a line end.
    pub fn highlight(&self, offset: usize) -> Vec<(Range<usize>, bool)> {
        if let Some((t, _, after)) = self.context(offset) {
            return self.do_highlight(t, after);
        }
        if offset == 0 || offset >= self.text.len() {
            return Vec::new();
        }
        let blank = |c: &u8| *c == b' ' || *c == b'\t';
        let back = offset - self.text[..offset].iter().rev().take_while(|c| blank(c)).count();
        if (1..offset).contains(&back) {
            if let Some((t, _, _)) = self.context(back) {
                return self.do_highlight(t, true);
            }
        }
        if self.text[offset] != b'\n' {
            let ahead = offset + self.text[offset..].iter().take_while(|c| blank(c)).count();
            if ahead > offset {
                if let Some((t, _, _)) = self.context(ahead) {
                    return self.do_highlight(t, true);
                }
            }
        }
        Vec::new()
    }

    /// `doHighlight`: the brace and where its search stopped; at a left
    /// brace right after a right one (`)(`), that one too.
    fn do_highlight(&self, t: usize, adjusted: bool) -> Vec<(Range<usize>, bool)> {
        let mut out = self.highlight_brace(t);
        let at = self.braces[t].at;
        if self.braces[t].open && !adjusted && at > 0 {
            if let Some(r) = self.token_at(at - 1).filter(|&r| !self.braces[r].open) {
                out.extend(self.highlight_brace(r));
            }
        }
        out
    }

    fn highlight_brace(&self, t: usize) -> Vec<(Range<usize>, bool)> {
        let (stop, matched) = self.match_brace(t);
        std::iter::once(t).chain(stop).map(|i| (self.braces[i].range(), matched)).collect()
    }

    /// Move Caret to Matching Brace (MatchBraceAction): across the brace
    /// pair at the caret, else to the nearest unclosed opening brace before
    /// it (counting the brace at the caret, as IntelliJ's lexer iterator).
    pub fn navigation_target(&self, offset: usize) -> Option<usize> {
        if let Some((_, to, _)) = self.context(offset) {
            return Some(to);
        }
        let last = self.braces.partition_point(|t| t.at <= offset);
        let mut unopened = 0i32;
        for t in self.braces[..last].iter().rev() {
            unopened += if t.open { -1 } else { 1 };
            if unopened < 0 {
                return Some(t.at);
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

    /// `|` marks the caret; returns the highlighted braces as `«`…`»`
    /// marks (`‹`…`›` when unmatched).
    fn highlighted_in(lang: Lang, text: &str) -> String {
        let caret = text.find('|').unwrap();
        let text = text.replacen('|', "", 1);
        let code = Code::new(&text, lang);
        let mut found = code.highlight(caret);
        found.sort_by_key(|(r, _)| std::cmp::Reverse(r.start));
        let mut out = text.clone();
        for (r, matched) in found {
            let (l, rr) = if matched { ("«", "»") } else { ("‹", "›") };
            out.insert_str(r.end, rr);
            out.insert_str(r.start, l);
        }
        out
    }

    fn highlighted(text: &str) -> String {
        highlighted_in(Lang::Kotlin, text)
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
    fn angle_brackets_pair_in_java_and_kotlin() {
        assert_eq!(highlighted("val m: Map<String, List<Int>|> = x"), "val m: Map<String, List«<»Int«>»> = x");
        assert_eq!(highlighted("val m: Map<String, List<Int>>| = x"), "val m: Map«<»String, List<Int>«>» = x");
        assert_eq!(highlighted_in(Lang::Java, "List<String>| xs;"), "List«<»String«>» xs;");
        // `<=` `>=` `->` aren't braces.
        assert_eq!(highlighted("if (a <= b|) {}"), "if «(»a <= b«)» {}");
        assert_eq!(highlighted("{ x -> y }|"), "«{» x -> y «}»");
        assert_eq!(highlighted_in(Lang::Java, "x >>= 1; f(a|)"), "x >>= 1; f«(»a«)»");
        // Only what could be a type argument list pairs
        // (`JavaBraceMatcherTest.testBinaryStatement`).
        assert_eq!(highlighted_in(Lang::Java, "int i = 3 <| 4 ? 5 > 6 : 1;"), "int i = 3 < 4 ? 5 > 6 : 1;");
        assert_eq!(highlighted("if (a <| b && c > d) {}"), "if (a < b && c > d) {}");
        assert_eq!(highlighted("if (a < b && c >| d) {}"), "if (a < b && c > d) {}");
        assert_eq!(highlighted_in(Lang::Java, "for (int i = 0; i <| n; i++) {}"), "for (int i = 0; i < n; i++) {}");
        assert_eq!(highlighted_in(Lang::Java, "ArrayList<|? extends @Anno String[]> f;"), "ArrayList«<»? extends @Anno String[]«>» f;");
        assert_eq!(highlighted_in(Lang::Java, "Map<K, /* v */ V>| m;"), "Map«<»K, /* v */ V«>» m;");
        assert_eq!(highlighted_in(Lang::Java, "ArrayList<|String"), "ArrayList<String");
        // Kotlin lets in more: `in` / `out`, `*`, `:`, `::`, `()`, `.`.
        assert_eq!(highlighted("class A<|in T, out F, *>"), "class A«<»in T, out F, *«>»");
        assert_eq!(highlighted("class A<|T : List<@Ann(B::class) Int>>"), "class A«<»T : List<@Ann(B::class) Int>«>»");
        assert_eq!(highlighted("val x: kotlin.collections.List<|kotlin.Int> = y"), "val x: kotlin.collections.List«<»kotlin.Int«>» = y");
        assert_eq!(highlighted("listOf<|`my type`>()"), "listOf«<»`my type`«>»()");
        // But not `?`, `->`, `..`, literals or strings.
        assert_eq!(highlighted("val s: List<|String?> = x"), "val s: List<String?> = x");
        assert_eq!(highlighted("val f: Map<|String, () -> Unit> = x"), "val f: Map<String, () -> Unit> = x");
        assert_eq!(highlighted("if (a <| 1 || b > \"x\") {}"), "if (a < 1 || b > \"x\") {}");
        // Only Java and Kotlin have them.
        assert_eq!(highlighted_in(Lang::Rust, "Vec<u8>|"), "Vec<u8>");
    }

    #[test]
    fn kotlin_string_templates_pair() {
        assert_eq!(highlighted("val s = \"a ${f(x)}| b\""), "val s = \"a «${»f(x)«}» b\"");
        assert_eq!(highlighted("val s = \"a |${x} b\""), "val s = \"a «${»x«}» b\"");
        // A `}` after `$name` is text.
        assert_eq!(highlighted("val s = \"$a}|\""), "val s = \"$a}\"");
        let text = "val s = \"${x}\"";
        let code = Code::new(text, Lang::Kotlin);
        assert_eq!(code.navigation_target(text.find('$').unwrap()), Some(text.find('}').unwrap() + 1));
    }

    #[test]
    fn javadoc_braces_pair_as_intellij() {
        let java = |t: &str| highlighted_in(Lang::Java, t);
        assert_eq!(java("/** See {@link Foo}| */ class A {}"), "/** See «{»@link Foo«}» */ class A {}");
        assert_eq!(java("/** See |{@link #f(int)} */"), "/** See «{»@link #f(int)«}» */");
        // Balanced braces in a literal tag's text are text.
        assert_eq!(java("/** {@code if (a) { b(); }}| */"), "/** «{»@code if (a) { b(); }«}» */");
        assert_eq!(java("/** {@code a {b|} c} */"), "/** {@code a {b} c} */");
        // Parentheses, other comments and strings don't count.
        assert_eq!(java("/** f(a)| */"), "/** f(a) */");
        assert_eq!(java("/* {a}| */ // {b}\n"), "/* {a} */ // {b}\n");
        assert_eq!(java("/**/ {a}|"), "/**/ «{»a«}»");
        // A doc brace doesn't pair with a code brace.
        assert_eq!(java("/** { */ }|"), "/** { */ }");
        assert_eq!(highlighted("/** {@link Foo}| */"), "/** {@link Foo} */");
        let text = "/** {@link Foo} */";
        let code = Code::new(text, Lang::Java);
        assert_eq!(code.navigation_target(text.find("Foo").unwrap()), Some(text.find('{').unwrap()));
        assert_eq!(code.navigation_target(text.find('{').unwrap()), Some(text.find('}').unwrap() + 1));
    }

    #[test]
    fn mixed_braces_share_one_stack() {
        // A stray `]` is skipped; a `}` whose `{` is open pops past `(`.
        assert_eq!(highlighted("f(a]|)"), "f«(»a]«)»");
        assert_eq!(highlighted("{ f(|}"), "«{» f(«}»");
        assert_eq!(highlighted("{ f( }|"), "«{» f( «}»");
        // An unmatched brace alone isn't highlighted: only matched ones
        // make a context.
        assert_eq!(highlighted("f(|{ ]"), "f({ ]");
        // `)(` with the `)` unmatched: it shows as unmatched.
        assert_eq!(highlighted("a)|(b)"), "a‹)›«(»b«)»");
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
