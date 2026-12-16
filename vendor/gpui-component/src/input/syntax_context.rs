use std::rc::Rc;

#[cfg(feature = "tree-sitter")]
use gpui_base::input::Rope;
use gpui_base::input::SyntaxContextProvider;

/// A syntax-context provider for `language`, or `None` when no grammar is
/// compiled in (unknown language, plain text, or feature disabled).
#[cfg(feature = "tree-sitter")]
pub(crate) fn syntax_context_provider(language: &str) -> Option<Rc<dyn SyntaxContextProvider>> {
    use crate::highlighter::LanguageRegistry;

    let grammar = LanguageRegistry::singleton().grammar(language).ok()?;
    TreeSitterSyntaxContext::new(grammar, language)
        .map(|provider| Rc::new(provider) as Rc<dyn SyntaxContextProvider>)
}

/// No tree-sitter support: no provider, engine falls back to heuristics.
#[cfg(not(feature = "tree-sitter"))]
pub(crate) fn syntax_context_provider(_language: &str) -> Option<Rc<dyn SyntaxContextProvider>> {
    None
}

/// Tree-sitter backed syntax context for editing decisions.
///
/// Caches the tree for unchanged text and classifies an offset by
/// walking the named node and its ancestors for `string` / `comment` kinds.
/// Generic across grammars: no per-language queries needed for this coarse
/// classification.
#[cfg(feature = "tree-sitter")]
struct TreeSitterSyntaxContext {
    parser: std::cell::RefCell<tree_sitter::Parser>,
    /// The last queried text and its tree, or `None` when that text's parse
    /// ran out of budget. Cloning a `Rope` shares its storage, so the cache
    /// holds no second copy of the document.
    tree: std::cell::RefCell<Option<(Rope, Option<tree_sitter::Tree>)>>,
    /// The language's name, for grammars whose trees leave out string
    /// interpolation.
    language: String,
}

#[cfg(feature = "tree-sitter")]
impl TreeSitterSyntaxContext {
    /// Synchronous parse budget per query; mirrors the highlighter's sync path.
    const PARSE_BUDGET: std::time::Duration = std::time::Duration::from_millis(5);

    fn new(language: tree_sitter::Language, name: &str) -> Option<Self> {
        let mut parser = tree_sitter::Parser::new();
        parser.set_language(&language).ok()?;
        Some(Self {
            parser: std::cell::RefCell::new(parser),
            tree: std::cell::RefCell::new(None),
            language: name.to_lowercase(),
        })
    }

    /// Whether the comment starting at `start` opens with `#` or `//`.
    fn starts_line_comment(text: &Rope, start: usize) -> bool {
        match text.get_byte(start) {
            Some(b'#') => true,
            Some(b'/') => text.get_byte(start + 1) == Some(b'/'),
            _ => false,
        }
    }

    fn classify(kind: &str) -> Option<gpui_base::input::SyntaxContext> {
        let lower = kind.to_lowercase();
        if lower == "interpolation"
            || lower == "template_substitution"
            // Kotlin's `${…}`, Swift's `\(…)`.
            || lower == "interpolated_expression"
            // Bash's `"$(…)"`.
            || lower == "command_substitution"
        {
            Some(gpui_base::input::SyntaxContext::Code)
        } else if lower.contains("comment") {
            Some(gpui_base::input::SyntaxContext::Comment)
        } else if lower.contains("string")
            // `'x'`; Groovy's Java-based grammar parses `'java'` as one too.
            || lower == "character_literal"
            || lower == "char_literal"
            // XML attribute values, YAML quoted scalars.
            || lower == "attvalue"
            || lower.ends_with("quote_scalar")
        {
            Some(gpui_base::input::SyntaxContext::String)
        } else {
            None
        }
    }
}

#[cfg(feature = "tree-sitter")]
impl SyntaxContextProvider for TreeSitterSyntaxContext {
    fn context_at(&self, text: &Rope, offset: usize) -> gpui_base::input::SyntaxContext {
        self.contexts_at(text, &[offset])[0]
    }

    fn contexts_at(&self, text: &Rope, offsets: &[usize]) -> Vec<gpui_base::input::SyntaxContext> {
        use std::ops::ControlFlow;

        let mut cached = self.tree.borrow_mut();
        if cached
            .as_ref()
            .is_none_or(|(cached_text, _)| !crate::highlighter::same_text(cached_text, text))
        {
            let start = std::time::Instant::now();
            let mut progress = |_: &tree_sitter::ParseState| -> ControlFlow<()> {
                if start.elapsed() > Self::PARSE_BUDGET {
                    ControlFlow::Break(())
                } else {
                    ControlFlow::Continue(())
                }
            };
            let options = tree_sitter::ParseOptions::new().progress_callback(&mut progress);
            let mut parser = self.parser.borrow_mut();
            // No InputEdit is available here, so an old tree cannot be reused
            // after the source changes.
            let tree = parser.parse_with_options(
                &mut |byte_offset, _| crate::highlighter::parse_input_bytes(text, byte_offset),
                None,
                Some(options),
            );
            if tree.is_none() {
                // A timed-out parse must not resume against a different source.
                parser.reset();
            }
            // Remember a timed-out text too, so repeated queries on it answer
            // `Code` at once instead of spending the budget again.
            *cached = Some((text.clone(), tree));
        }
        let Some((_, Some(tree))) = cached.as_ref() else {
            return vec![gpui_base::input::SyntaxContext::Code; offsets.len()];
        };
        offsets
            .iter()
            .map(|&offset| Self::context_in(tree, text, offset.min(text.len()), &self.language))
            .collect()
    }
}

/// Junction: the syntax context at `offset` in `tree`, a parse of `text`.
/// Shared with the highlighter, which answers from its own tree.
#[cfg(feature = "tree-sitter")]
pub(crate) fn syntax_context_in_tree(
    tree: &tree_sitter::Tree,
    text: &Rope,
    offset: usize,
    language: &str,
) -> gpui_base::input::SyntaxContext {
    TreeSitterSyntaxContext::context_in(tree, text, offset, &language.to_lowercase())
}

#[cfg(feature = "tree-sitter")]
impl TreeSitterSyntaxContext {
    /// Whether `offset` lies between an interpolation's opening and closing
    /// delimiters in the string literal `string`: Kotlin's `${`…`}` and
    /// Swift's `\(`…`)` are tokens beside an `interpolated_expression` that
    /// covers only the expression. In Kotlin an empty `${}`, as just typed,
    /// parses as an error; Groovy's grammar has no interpolation at all, so
    /// its GStrings are read character by character.
    fn inside_interpolation(string: tree_sitter::Node, text: &Rope, offset: usize, language: &str) -> bool {
        let mut cursor = string.walk();
        let mut open = false;
        for child in string.children(&mut cursor) {
            match child.kind() {
                "interpolation_expression_start" | "\\(" if child.end_byte() <= offset => open = true,
                "interpolation_expression_end" | ")" if child.end_byte() <= offset => open = false,
                "interpolation_expression_end" | ")" => return open && child.start_byte() >= offset,
                _ if child.start_byte() > offset => break,
                _ => {}
            }
        }
        match language {
            "kotlin" => {
                offset >= 2
                    && text.get_byte(offset - 2) == Some(b'$')
                    && text.get_byte(offset - 1) == Some(b'{')
                    && text.get_byte(offset) == Some(b'}')
            }
            "groovy" => {
                let start = string.start_byte();
                if text.get_byte(start) != Some(b'"') || offset <= start {
                    return false;
                }
                let bytes: Vec<u8> = text.slice(start..offset).bytes().collect();
                let mut depth = 0usize;
                let mut i = 0;
                while i < bytes.len() {
                    match bytes[i] {
                        b'\\' => i += 1,
                        b'$' if depth == 0 && bytes.get(i + 1) == Some(&b'{') => {
                            depth = 1;
                            i += 1;
                        }
                        b'{' if depth > 0 => depth += 1,
                        b'}' if depth > 0 => depth -= 1,
                        _ => {}
                    }
                    i += 1;
                }
                depth > 0
            }
            _ => false,
        }
    }

    fn context_in(
        tree: &tree_sitter::Tree,
        text: &Rope,
        offset: usize,
        language: &str,
    ) -> gpui_base::input::SyntaxContext {
        let mut node = tree.root_node().descendant_for_byte_range(offset, offset);
        // At the very end the range may match nothing; try the last byte.
        if node.is_none() && offset > 0 {
            node = tree
                .root_node()
                .descendant_for_byte_range(offset - 1, offset - 1);
        }
        let mut current = node;
        while let Some(n) = current {
            if n.is_named() {
                if let Some(context) = Self::classify(n.kind()) {
                    // Just before `${` or just after its `}` is still the
                    // string around the interpolation.
                    if context == gpui_base::input::SyntaxContext::Code
                        && (offset <= n.start_byte() || offset >= n.end_byte())
                    {
                        current = n.parent();
                        continue;
                    }
                    // Inserting before a comment is outside it, as IntelliJ's
                    // lexer iterator sees the comment start after the caret.
                    if context == gpui_base::input::SyntaxContext::Comment && offset == n.start_byte() {
                        current = n.parent();
                        continue;
                    }
                    // String delimiters delimit the scope: inserting at its start
                    // is outside, while inserting before its end is inside.
                    if context == gpui_base::input::SyntaxContext::String
                        && offset == n.start_byte()
                        && matches!(
                            n.kind(),
                            "string"
                                | "string_literal"
                                | "raw_string_literal"
                                | "template_string"
                                | "string_start"
                                | "character_literal"
                                | "char_literal"
                                | "AttValue"
                                | "double_quote_scalar"
                                | "single_quote_scalar"
                                | "line_string_literal"
                                | "multi_line_string_literal"
                        )
                    {
                        return gpui_base::input::SyntaxContext::Code;
                    }
                    let literal = match n.kind() {
                        "string_content" | "string_fragment" | "multiline_string_fragment" | "line_str_text" | "multi_line_str_text" => n.parent(),
                        _ => Some(n),
                    }
                    .filter(|literal| {
                        matches!(literal.kind(), "string_literal" | "line_string_literal" | "multi_line_string_literal")
                    });
                    if context == gpui_base::input::SyntaxContext::String
                        && literal.is_some_and(|literal| Self::inside_interpolation(literal, text, offset, language))
                    {
                        return gpui_base::input::SyntaxContext::Code;
                    }
                    return context;
                }
            }
            current = n.parent();
        }
        // A zero-width query at a line comment's end may select the enclosing
        // node. Insertion there still extends the comment, unlike insertion
        // after a block comment's closing delimiter.
        if offset > 0 && !matches!(text.byte(offset - 1), b'\n' | b'\r') {
            let mut previous = tree
                .root_node()
                .descendant_for_byte_range(offset - 1, offset);
            while let Some(node) = previous {
                if node.end_byte() == offset
                    && Self::classify(node.kind()) == Some(gpui_base::input::SyntaxContext::Comment)
                {
                    if node.kind() == "line_comment"
                        || (node.kind() == "comment"
                            && Self::starts_line_comment(text, node.start_byte()))
                    {
                        return gpui_base::input::SyntaxContext::Comment;
                    }
                }
                previous = node.parent();
            }
        }
        gpui_base::input::SyntaxContext::Code
    }
}

#[cfg(all(test, feature = "tree-sitter"))]
mod tests {
    use super::*;


    fn json_provider() -> Rc<dyn SyntaxContextProvider> {
        syntax_context_provider("json").expect("json grammar must be compiled in")
    }

    #[cfg(all(feature = "tree-sitter-python", feature = "tree-sitter-rust"))]
    #[test]
    fn comment_end_tracks_insertion_context() {
        use gpui_base::input::{Rope, SyntaxContext};
        for (language, source, offset, expected) in [
            ("python", "# note", 6, SyntaxContext::Comment),
            ("python", "# note\n", 6, SyntaxContext::Comment),
            ("python", "# note\n", 7, SyntaxContext::Code),
            ("rust", "// note", 7, SyntaxContext::Comment),
            ("rust", "/// note\n", 8, SyntaxContext::Comment),
            ("rust", "/// note\n", 9, SyntaxContext::Code),
            ("rust", "/* note */", 10, SyntaxContext::Code),
        ] {
            let provider = syntax_context_provider(language).unwrap();
            assert_eq!(
                provider.context_at(&Rope::from_str(source), offset),
                expected,
                "{source:?} at {offset}"
            );
        }
    }

    #[cfg(feature = "tree-sitter-cmake")]
    #[test]
    fn closed_bracket_comment_is_not_a_line_comment() {
        use gpui_base::input::{Rope, SyntaxContext};
        let provider = syntax_context_provider("cmake").unwrap();
        let text = Rope::from_str("#[[ note ]]");
        assert_eq!(provider.context_at(&text, text.len()), SyntaxContext::Code);
    }

    #[test]
    fn json_string_content_is_string_context() {
        use gpui_base::input::{Rope, SyntaxContext};

        let provider = json_provider();
        // {"key": "value"} — offset inside "value".
        let text = Rope::from_str(r#"{"key": "value"}"#);
        assert_eq!(
            provider.context_at(&text, 10),
            SyntaxContext::String,
            "inside string literal"
        );
    }

    #[test]
    fn json_punctuation_is_code_context() {
        use gpui_base::input::{Rope, SyntaxContext};

        let provider = json_provider();
        let text = Rope::from_str(r#"{"key": "value"}"#);
        assert_eq!(
            provider.context_at(&text, 0),
            SyntaxContext::Code,
            "opening brace"
        );
        assert_eq!(
            provider.context_at(&text, 7),
            SyntaxContext::Code,
            "colon between pairs"
        );
    }

    #[test]
    fn test_changed_source_matches_fresh_provider() {
        use gpui_base::input::{Rope, SyntaxContext};
        let provider = json_provider();
        let old = Rope::from_str(r#"{"key": "value"}"#);
        assert_eq!(provider.context_at(&old, 10), SyntaxContext::String);
        let new = Rope::from_str(r#"{"key": 1234567}"#);
        let fresh = json_provider().context_at(&new, 10);
        assert_eq!(fresh, SyntaxContext::Code);
        assert_eq!(provider.context_at(&new, 10), fresh);
    }

    #[test]
    fn unknown_language_has_no_provider() {
        assert!(syntax_context_provider("not-a-language").is_none());
    }
}
