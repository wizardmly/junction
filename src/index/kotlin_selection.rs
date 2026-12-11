//! Extend Selection (Ctrl+W) for Kotlin, as IntelliJ's: `SelectWordHandler`
//! walks up the PSI from the element at the caret and, at each element,
//! asks every selectioner (`WordSelectioner`, `LineCommentSelectioner`,
//! `NaturalLanguageTextSelectioner` and the Kotlin plugin's
//! `Kotlin*Selectioner`s) for ranges; the smallest range around the
//! selection wins, from the first element that has one. The tree-sitter
//! tree is first turned into the shape of Kotlin's PSI ([Psi]): a call
//! `a.b(c)` is `a` `.` `b(c)`, a lambda's statements are a block without
//! braces, comments before and after a declaration belong to it, and so on.

use std::ops::Range;

use tree_sitter::{Node, Tree};

/// The next larger selection around `sel`, the caret staying at `caret`;
/// none when the whole text is selected.
pub fn extend(tree: &Tree, text: &str, sel: Range<usize>, caret: usize) -> Option<Range<usize>> {
    let psi = Psi::build(tree, text);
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
                    return None;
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
        for r in psi.candidates(e, caret) {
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
fn adjust_caret(text: &str, caret: usize, sel: &Range<usize>) -> usize {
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
fn is_ident(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '$'
}

fn is_space_or_tab(b: u8) -> bool {
    b == b' ' || b == b'\t'
}

/// `SelectWordUtil.canWhiteSpaceBeExpanded` (with the advanced setting
/// "editor.selection.expand-whitespaces" on): a caret or selection in
/// whitespace next to spaces selects the spaces first.
fn can_whitespace_expand(text: &str, ws: Range<usize>, caret: usize, sel: &Range<usize>) -> bool {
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

const ROOT: usize = 0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum K {
    File,
    /// A token: a keyword, a punctuation mark.
    Token,
    /// An expression or any other element.
    Expr,
    /// An element that isn't an expression (a value argument, modifiers…).
    Other,
    Comment,
    KDoc,
    KDocSection,
    Decl,
    Destructuring,
    Parameter,
    ObjectDecl,
    FunctionLiteral,
    LambdaArgument,
    Call,
    DotQualified,
    SafeQualified,
    Block,
    When,
    WhenEntry,
    ParamList,
    ArgList,
    TypeParamList,
    TypeArgList,
    /// `[…]` of `a[i]`.
    Indices,
    /// A PSI container node (a label qualifier…): no range of its own.
    Container,
    ClassBody,
    StringTemplate,
    TypeRef,
    SuperTypeList,
    Return,
}

#[derive(Debug)]
struct N {
    kind: K,
    range: Range<usize>,
    /// The tree-sitter kind, or the token's text.
    ts: &'static str,
    parent: usize,
    children: Vec<usize>,
}

/// An element: a node, or whitespace between a node's children.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum El {
    Node(usize),
    Ws { start: usize, end: usize, parent: usize },
}

struct Psi<'t> {
    text: &'t str,
    nodes: Vec<N>,
    /// Where tokens start and end: the highlighter's lexeme boundaries.
    lexemes: Vec<usize>,
}

impl<'t> Psi<'t> {
    fn build(tree: &Tree, text: &'t str) -> Self {
        let mut psi = Psi { text, nodes: Vec::new(), lexemes: Vec::new() };
        psi.add(K::File, 0..text.len(), "source_file", usize::MAX);
        let root = tree.root_node();
        psi.children_of(root, ROOT);
        psi.move_accessors(ROOT);
        psi.bind_comments(ROOT);
        psi.lexemes.sort_unstable();
        psi.lexemes.dedup();
        psi
    }

    fn add(&mut self, kind: K, range: Range<usize>, ts: &'static str, parent: usize) -> usize {
        let i = self.nodes.len();
        if matches!(kind, K::Token | K::Comment | K::KDoc) {
            self.lexemes.push(range.start);
            self.lexemes.push(range.end);
        }
        self.nodes.push(N { kind, range, ts, parent, children: Vec::new() });
        if parent != usize::MAX {
            self.nodes[parent].children.push(i);
        }
        i
    }

    fn children_of(&mut self, n: Node, parent: usize) {
        let mut c = n.walk();
        let kids: Vec<Node> = n.children(&mut c).collect();
        for k in kids {
            self.node(k, parent);
        }
    }

    /// Adds `n` (in Kotlin's PSI shape) under `parent`.
    fn node(&mut self, n: Node, parent: usize) {
        let text = self.text;
        let r = n.byte_range();
        if r.end > text.len() || !text.is_char_boundary(r.start) || !text.is_char_boundary(r.end) {
            return;
        }
        let kind = n.kind();
        if !n.is_named() {
            // A token the parser made up (`;` re-read into whitespace).
            if r.is_empty() || text[r.clone()].trim().is_empty() {
                return;
            }
            self.add(K::Token, r, kind, parent);
            return;
        }
        if n.child_count() == 0 {
            let k = match kind {
                "line_comment" => K::Comment,
                "multiline_comment" if text[r.clone()].starts_with("/**") && r.len() > 4 => {
                    let doc = self.add(K::KDoc, r.clone(), kind, parent);
                    self.kdoc(doc);
                    return;
                }
                "multiline_comment" => K::Comment,
                _ => K::Expr,
            };
            let i = self.add(k, r.clone(), kind, parent);
            if k == K::Expr {
                self.lexemes.push(r.start);
                self.lexemes.push(r.end);
            }
            let _ = i;
            return;
        }
        let ts_parent = n.parent().map(|p| p.kind()).unwrap_or("");
        match kind {
            "ERROR" | "navigation_suffix" | "call_suffix" | "when_subject" | "interpolated_expression" | "binding_pattern_kind" | "multi_variable_declaration" | "statements" => {
                self.children_of(n, parent)
            }
            "variable_declaration" if ts_parent == "property_declaration" => self.children_of(n, parent),
            "variable_declaration" => {
                let i = self.add(K::Parameter, r, kind, parent);
                self.children_of(n, i);
            }
            "function_body" | "control_structure_body" => {
                if n.child(0).is_some_and(|c| c.kind() == "{") {
                    let i = self.add(K::Block, r, kind, parent);
                    self.children_of(n, i);
                } else {
                    self.children_of(n, parent);
                }
            }
            "call_expression" => self.call(n, parent),
            "navigation_expression" => {
                let op = n.child(1).and_then(|s| s.child(0)).map(|o| o.kind()).unwrap_or(".");
                let k = match op {
                    "." => K::DotQualified,
                    "?." => K::SafeQualified,
                    _ => K::Expr,
                };
                let i = self.add(k, r, kind, parent);
                self.children_of(n, i);
            }
            "lambda_literal" => self.lambda(n, parent),
            "annotated_lambda" => {
                let i = self.add(K::LambdaArgument, r, kind, parent);
                self.children_of(n, i);
            }
            "value_arguments" => self.wrapped(n, K::ArgList, parent),
            "function_value_parameters" | "lambda_parameters" => self.wrapped(n, K::ParamList, parent),
            "type_parameters" => self.wrapped(n, K::TypeParamList, parent),
            "type_arguments" => self.wrapped(n, K::TypeArgList, parent),
            "indexing_suffix" => self.wrapped(n, K::Indices, parent),
            "primary_constructor" => self.primary_constructor(n, parent),
            "parameter" | "class_parameter" | "type_parameter" => {
                let i = self.add(K::Parameter, r, kind, parent);
                self.children_of(n, i);
            }
            "property_declaration" => {
                let destructuring = {
                    let mut c = n.walk();
                    let found = n.children(&mut c).any(|c| c.kind() == "multi_variable_declaration");
                    found
                };
                let i = self.add(if destructuring { K::Destructuring } else { K::Decl }, r, kind, parent);
                self.children_of(n, i);
            }
            "function_declaration" | "getter" | "setter" | "type_alias" | "enum_entry" => {
                let i = self.add(K::Decl, r, kind, parent);
                self.children_of(n, i);
            }
            "class_declaration" | "object_declaration" | "companion_object" => {
                let k = if kind == "class_declaration" { K::Decl } else { K::ObjectDecl };
                let i = self.add(k, r, kind, parent);
                self.with_super_types(n, i);
            }
            "object_literal" => {
                let e = self.add(K::Expr, r.clone(), kind, parent);
                let i = self.add(K::ObjectDecl, r, kind, e);
                self.with_super_types(n, i);
            }
            "anonymous_initializer" | "secondary_constructor" => {
                let i = self.add(K::Decl, r, kind, parent);
                self.with_braced_block(n, i);
            }
            "try_expression" | "catch_block" | "finally_block" => {
                let i = self.add(if kind == "try_expression" { K::Expr } else { K::Other }, r, kind, parent);
                self.with_braced_block(n, i);
            }
            "when_expression" => {
                let i = self.add(K::When, r, kind, parent);
                self.children_of(n, i);
            }
            "when_entry" => {
                let i = self.add(K::WhenEntry, r, kind, parent);
                self.children_of(n, i);
            }
            "class_body" | "enum_class_body" => {
                let i = self.add(K::ClassBody, r, kind, parent);
                self.children_of(n, i);
            }
            "string_literal" => self.string(n, parent),
            "jump_expression" => self.jump(n, parent),
            "user_type" | "nullable_type" | "function_type" | "parenthesized_type" | "not_nullable_type" | "receiver_type"
                if !matches!(ts_parent, "nullable_type" | "not_nullable_type" | "parenthesized_type" | "receiver_type") =>
            {
                let t = self.add(K::TypeRef, r.clone(), kind, parent);
                let i = self.add(K::Other, r, kind, t);
                self.children_of(n, i);
            }
            "value_argument" | "modifiers" | "type_projection" | "import_list" | "import_header" | "package_header" | "delegation_specifier"
            | "constructor_invocation" | "when_condition" | "type_constraints" | "type_constraint" | "annotation" | "file_annotation" => {
                let i = self.add(K::Other, r, kind, parent);
                self.children_of(n, i);
            }
            _ => {
                let i = self.add(K::Expr, r, kind, parent);
                self.children_of(n, i);
            }
        }
    }

    /// `a.b(c)` is `a` `.` `b(c)`; `f(x) { … }` a call with a lambda
    /// argument.
    fn call(&mut self, n: Node, parent: usize) {
        let r = n.byte_range();
        let callee = n.child(0);
        let nav = callee.filter(|c| c.kind() == "navigation_expression");
        let suffix = nav.and_then(|c| c.child(1)).filter(|s| s.kind() == "navigation_suffix");
        let op = suffix.and_then(|s| s.child(0)).map(|o| o.kind());
        let name = suffix.and_then(|s| s.child(1));
        if let (Some(nav), Some(suffix), Some(op @ ("." | "?.")), Some(name)) = (nav, suffix, op, name) {
            let q = self.add(if op == "." { K::DotQualified } else { K::SafeQualified }, r.clone(), "call_expression", parent);
            if let Some(receiver) = nav.child(0) {
                self.node(receiver, q);
            }
            if let Some(o) = suffix.child(0) {
                self.node(o, q);
            }
            let call = self.add(K::Call, name.start_byte()..r.end, "call_expression", q);
            self.node(name, call);
            let mut c = n.walk();
            let rest: Vec<Node> = n.children(&mut c).skip(1).collect();
            for k in rest {
                self.node(k, call);
            }
            return;
        }
        let call = self.add(K::Call, r, "call_expression", parent);
        self.children_of(n, call);
    }

    /// `{ a -> … }`: a lambda expression around a function literal, whose
    /// statements (and comments) between `->` (or `{`) and `}` are a block
    /// without braces.
    fn lambda(&mut self, n: Node, parent: usize) {
        let r = n.byte_range();
        let lambda = self.add(K::Expr, r.clone(), "lambda_literal", parent);
        let lit = self.add(K::FunctionLiteral, r, "lambda_literal", lambda);
        let mut c = n.walk();
        let kids: Vec<Node> = n.children(&mut c).collect();
        let body_from = kids.iter().position(|k| k.kind() == "->").or_else(|| kids.iter().position(|k| k.kind() == "{")).map_or(0, |i| i + 1);
        let body_to = kids.iter().rposition(|k| k.kind() == "}").unwrap_or(kids.len());
        for (i, k) in kids.iter().enumerate() {
            if i == body_from && body_from < body_to {
                let body = &kids[body_from..body_to];
                let start = body.first().map(|b| b.start_byte()).unwrap_or(0);
                let end = body.last().map(|b| b.end_byte()).unwrap_or(0);
                let block = self.add(K::Block, start..end, "statements", lit);
                for b in body {
                    self.node(*b, block);
                }
            }
            if i < body_from || i >= body_to {
                self.node(*k, lit);
            }
        }
    }

    /// A list with its own PSI node.
    fn wrapped(&mut self, n: Node, kind: K, parent: usize) {
        let i = self.add(kind, n.byte_range(), n.kind(), parent);
        self.children_of(n, i);
    }

    /// `class A private constructor(x: Int)`: the constructor, its
    /// parameter list from `(` to `)`.
    fn primary_constructor(&mut self, n: Node, parent: usize) {
        let i = self.add(K::Decl, n.byte_range(), n.kind(), parent);
        let mut c = n.walk();
        let kids: Vec<Node> = n.children(&mut c).collect();
        let open = kids.iter().position(|k| k.kind() == "(");
        let close = kids.iter().rposition(|k| k.kind() == ")");
        let (Some(open), Some(close)) = (open, close) else {
            for k in kids {
                self.node(k, i);
            }
            return;
        };
        for k in &kids[..open] {
            self.node(*k, i);
        }
        let list = self.add(K::ParamList, kids[open].start_byte()..kids[close].end_byte(), "class_parameters", i);
        for k in &kids[open..=close] {
            self.node(*k, list);
        }
        for k in &kids[close + 1..] {
            self.node(*k, i);
        }
    }

    /// A class's children, its super types (after `:`) as one list.
    fn with_super_types(&mut self, n: Node, i: usize) {
        let mut c = n.walk();
        let kids: Vec<Node> = n.children(&mut c).collect();
        let colon = kids.iter().position(|k| k.kind() == ":");
        let end = kids.iter().position(|k| matches!(k.kind(), "class_body" | "enum_class_body" | "type_constraints")).unwrap_or(kids.len());
        let list = colon.and_then(|colon| {
            let first = (colon + 1..end).find(|&j| kids[j].kind() != "line_comment" && kids[j].kind() != "multiline_comment")?;
            let last = (first..end).rev().find(|&j| kids[j].kind() == "delegation_specifier" || kids[j].kind() == "ERROR")?;
            Some(first..last + 1)
        });
        for (j, k) in kids.iter().enumerate() {
            if let Some(list) = list.clone().filter(|l| l.start == j) {
                let l = self.add(K::SuperTypeList, kids[list.start].start_byte()..kids[list.end - 1].end_byte(), "super_type_list", i);
                for k in &kids[list] {
                    self.node(*k, l);
                }
            }
            if list.as_ref().is_some_and(|l| l.contains(&j)) {
                continue;
            }
            self.node(*k, i);
        }
    }

    /// `init { … }`, `try { … }`: the braces and what's between them are a
    /// block.
    fn with_braced_block(&mut self, n: Node, i: usize) {
        let mut c = n.walk();
        let kids: Vec<Node> = n.children(&mut c).collect();
        let open = kids.iter().position(|k| k.kind() == "{");
        let close = open.and_then(|o| (o..kids.len()).find(|&j| kids[j].kind() == "}"));
        for (j, k) in kids.iter().enumerate() {
            if let (Some(open), Some(close)) = (open, close) {
                if j == open {
                    let b = self.add(K::Block, kids[open].start_byte()..kids[close].end_byte(), "block", i);
                    for k in &kids[open..=close] {
                        self.node(*k, b);
                    }
                }
                if (open..=close).contains(&j) {
                    continue;
                }
            }
            self.node(*k, i);
        }
    }

    /// A string template: its entries, `$x` and `${…}` each one.
    fn string(&mut self, n: Node, parent: usize) {
        let s = self.add(K::StringTemplate, n.byte_range(), "string_literal", parent);
        let mut c = n.walk();
        let kids: Vec<Node> = n.children(&mut c).collect();
        let mut j = 0;
        while j < kids.len() {
            let k = kids[j];
            match k.kind() {
                "interpolation_identifier_start" if j + 1 < kids.len() => {
                    let e = self.add(K::Other, k.start_byte()..kids[j + 1].end_byte(), "short_template_entry", s);
                    self.add(K::Token, k.byte_range(), "$", e);
                    self.node(kids[j + 1], e);
                    j += 2;
                }
                "interpolation_expression_start" => {
                    let end = (j..kids.len()).find(|&e| kids[e].kind() == "interpolation_expression_end").unwrap_or(kids.len() - 1);
                    let e = self.add(K::Other, k.start_byte()..kids[end].end_byte(), "long_template_entry", s);
                    self.add(K::Token, k.byte_range(), "${", e);
                    for k in &kids[j + 1..end] {
                        self.node(*k, e);
                    }
                    if end > j {
                        self.add(K::Token, kids[end].byte_range(), "}", e);
                    }
                    j = end + 1;
                }
                "interpolation_expression_end" | "interpolation_identifier_start" => {
                    self.add(K::Token, k.byte_range(), "$", s);
                    j += 1;
                }
                _ => {
                    self.node(k, s);
                    j += 1;
                }
            }
        }
    }

    /// `return@label value`: the keyword, then `@label`.
    fn jump(&mut self, n: Node, parent: usize) {
        let is_return = n.child(0).is_some_and(|k| k.kind().starts_with("return"));
        let i = self.add(if is_return { K::Return } else { K::Expr }, n.byte_range(), "jump_expression", parent);
        let mut c = n.walk();
        let kids: Vec<Node> = n.children(&mut c).collect();
        let mut j = 0;
        while j < kids.len() {
            let k = kids[j];
            if !k.is_named() && k.kind().ends_with('@') && kids.get(j + 1).is_some_and(|l| l.kind() == "label") {
                let r = k.byte_range();
                self.add(K::Token, r.start..r.end - 1, "keyword", i);
                let q = self.add(K::Container, r.end - 1..kids[j + 1].end_byte(), "label_qualifier", i);
                let l = self.add(K::Expr, r.end - 1..kids[j + 1].end_byte(), "label", q);
                self.lexemes.extend([r.end - 1, kids[j + 1].end_byte()]);
                let _ = l;
                j += 2;
                continue;
            }
            self.node(k, i);
            j += 1;
        }
    }

    /// A KDoc's section, its lines' text and tags.
    fn kdoc(&mut self, doc: usize) {
        let text = self.text;
        let r = self.nodes[doc].range.clone();
        let inner = r.start + 3..r.end.saturating_sub(2).max(r.start + 3);
        let section = self.add(K::KDocSection, inner.clone(), "kdoc_section", doc);
        let mut line_start = inner.start;
        let mut first = true;
        while line_start < inner.end {
            let line_end = text[line_start..inner.end].find('\n').map_or(inner.end, |i| line_start + i);
            let mut at = line_start;
            if !first {
                at += text[at..line_end].len() - text[at..line_end].trim_start_matches([' ', '\t']).len();
                if text[at..line_end].starts_with('*') {
                    at += 1;
                }
            }
            first = false;
            let content = &text[at..line_end];
            let trimmed = content.trim_start_matches([' ', '\t']);
            if trimmed.starts_with('@') {
                let tag_start = line_end - trimmed.len();
                let tag_end = tag_start + trimmed.trim_end().len();
                let tag = self.add(K::Other, tag_start..tag_end, "kdoc_tag", section);
                let name_end = tag_start + trimmed.find(|c: char| c.is_whitespace()).unwrap_or(trimmed.trim_end().len());
                self.add(K::Token, tag_start..name_end, "kdoc_tag_name", tag);
                let mut rest = name_end;
                let name = &text[tag_start + 1..name_end];
                let skip_ws = |at: usize| at + text[at..tag_end].len() - text[at..tag_end].trim_start().len();
                if matches!(name, "param" | "property" | "throws" | "exception" | "see" | "sample" | "constructor" | "receiver") {
                    let s = skip_ws(rest);
                    let e = s + text[s..tag_end].find(char::is_whitespace).unwrap_or(tag_end - s);
                    if s < e {
                        let link = self.add(K::Other, s..e, "kdoc_link", tag);
                        self.add(K::Token, s..e, "kdoc_name", link);
                        rest = e;
                    }
                }
                let s = skip_ws(rest);
                if s < tag_end {
                    self.add(K::Token, s..tag_end, "kdoc_text", tag);
                }
            } else if !content.trim().is_empty() {
                self.add(K::Token, at..line_end, "kdoc_text", section);
            }
            line_start = line_end + 1;
        }
    }

    /// The parser leaves a property's getter and setter after it, as
    /// siblings: they go into the property.
    fn move_accessors(&mut self, i: usize) {
        let kids = self.nodes[i].children.clone();
        let mut keep = Vec::with_capacity(kids.len());
        for &k in &kids {
            let is_accessor = matches!(self.nodes[k].ts, "getter" | "setter");
            let prop = keep.iter().rev().copied().find(|&p: &usize| !matches!(self.nodes[p].kind, K::Comment | K::KDoc));
            if is_accessor && prop.is_some_and(|p| matches!(self.nodes[p].ts, "property_declaration")) {
                let p = prop.unwrap();
                // Comments between the property and its accessor move too.
                while keep.last().is_some_and(|&l| l != p) {
                    let c = keep.pop().unwrap();
                    self.adopt(p, c);
                }
                self.adopt(p, k);
                continue;
            }
            keep.push(k);
        }
        self.nodes[i].children = keep;
        for k in self.nodes[i].children.clone() {
            self.move_accessors(k);
        }
    }

    /// Makes `child` the last child of `parent`, which grows over it.
    fn adopt(&mut self, parent: usize, child: usize) {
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

    /// Kotlin's comment binders: a declaration takes the comments on the
    /// lines right above it (a KDoc above it, whatever is between), and
    /// the ones after it on its last line.
    fn bind_comments(&mut self, i: usize) {
        let text = self.text;
        let mut j = 0;
        while j < self.nodes[i].children.len() {
            let kids = self.nodes[i].children.clone();
            let d = kids[j];
            if !matches!(self.nodes[d].kind, K::Decl | K::ObjectDecl | K::Destructuring) {
                j += 1;
                continue;
            }
            let is_comment = |psi: &Self, c: usize| matches!(psi.nodes[c].kind, K::Comment | K::KDoc);
            // Before: back to the previous non-comment.
            let mut first = j;
            while first > 0 && is_comment(self, kids[first - 1]) {
                first -= 1;
            }
            let mut take_from = j;
            if let Some(doc) = (first..j).rev().find(|&c| self.nodes[kids[c]].kind == K::KDoc) {
                take_from = doc;
            } else {
                let mut c = j;
                while c > first {
                    let gap = &text[self.nodes[kids[c - 1]].range.end..self.nodes[kids[c]].range.start];
                    if gap.matches('\n').count() > 1 {
                        break;
                    }
                    let comment = &self.nodes[kids[c - 1]];
                    let own_line = {
                        let before_start = if c - 1 == 0 { self.nodes[i].range.start } else { self.nodes[kids[c - 2]].range.end };
                        let lead = &text[before_start..comment.range.start];
                        lead.contains('\n') || (c - 1 == 0 && lead.trim().is_empty() && i == ROOT)
                    };
                    if !own_line {
                        break;
                    }
                    c -= 1;
                    take_from = c;
                }
            }
            // After: comments on the same line.
            let mut take_to = j + 1;
            while take_to < kids.len() && is_comment(self, kids[take_to]) {
                let gap = &text[self.nodes[kids[take_to - 1]].range.end..self.nodes[kids[take_to]].range.start];
                if gap.contains('\n') {
                    break;
                }
                take_to += 1;
            }
            for &c in kids[take_from..j].iter().chain(&kids[j + 1..take_to]) {
                self.nodes[c].parent = d;
                self.nodes[d].children.push(c);
                let r = self.nodes[c].range.clone();
                let dr = &mut self.nodes[d].range;
                dr.start = dr.start.min(r.start);
                dr.end = dr.end.max(r.end);
            }
            let mut dk = std::mem::take(&mut self.nodes[d].children);
            dk.sort_by_key(|&c| self.nodes[c].range.start);
            self.nodes[d].children = dk;
            let mut new_kids = kids[..take_from].to_vec();
            new_kids.push(d);
            new_kids.extend_from_slice(&kids[take_to..]);
            self.nodes[i].children = new_kids;
            j = take_from + 1;
        }
        for k in self.nodes[i].children.clone() {
            self.bind_comments(k);
        }
    }

    fn range(&self, e: El) -> Range<usize> {
        match e {
            El::Node(i) => self.nodes[i].range.clone(),
            El::Ws { start, end, .. } => start..end,
        }
    }

    fn parent(&self, e: El) -> Option<usize> {
        match e {
            El::Node(i) => Some(self.nodes[i].parent).filter(|&p| p != usize::MAX),
            El::Ws { parent, .. } => Some(parent),
        }
    }

    fn kind(&self, e: El) -> Option<K> {
        match e {
            El::Node(i) => Some(self.nodes[i].kind),
            El::Ws { .. } => None,
        }
    }

    fn is_ws(&self, e: El) -> bool {
        matches!(e, El::Ws { .. })
    }

    /// Whitespace, or an element of nothing but spaces.
    fn is_blank(&self, e: El) -> bool {
        self.is_ws(e) || self.text[self.range(e)].trim().is_empty()
    }

    /// The deepest element at `at`.
    fn element_at(&self, at: usize) -> El {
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
    fn siblings_of(&self, parent: usize) -> Vec<El> {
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

    fn next_sibling(&self, e: El) -> Option<El> {
        let parent = self.parent(e)?;
        let sibs = self.siblings_of(parent);
        let i = sibs.iter().position(|s| *s == e)?;
        sibs.get(i + 1).copied()
    }

    /// Every selectioner's ranges at `e`.
    fn candidates(&self, e: El, caret: usize) -> Vec<Range<usize>> {
        let text = self.text;
        let mut out = Vec::new();
        let r = self.range(e);
        let kind = self.kind(e);
        let parent = self.parent(e);
        let parent_kind = parent.map(|p| self.nodes[p].kind);
        let ts = match e {
            El::Node(i) => self.nodes[i].ts,
            El::Ws { .. } => "",
        };
        let is_brace = matches!(ts, "{" | "}") && kind == Some(K::Token);
        let block_like = |k: Option<K>| matches!(k, Some(K::Block | K::When));
        // WordSelectioner, with the Kotlin filter.
        let filtered = matches!(kind, Some(K::Comment | K::KDoc | K::KDocSection | K::ParamList | K::ArgList | K::TypeParamList | K::TypeArgList | K::Block | K::When | K::Indices | K::Container))
            || (is_brace && block_like(parent_kind));
        if !filtered {
            out.extend(self.base_select(e, caret));
            self.add_word(caret, &mut out);
        }
        match kind {
            Some(K::Comment) => {
                // LineCommentSelectioner: the comment, its word, the comments
                // around it (whitespace only between).
                out.extend(base_select_range(text, r.clone()));
                self.add_word(caret, &mut out);
                if let Some(p) = parent {
                    let sibs = self.siblings_of(p);
                    let at = sibs.iter().position(|s| *s == e).unwrap_or(0);
                    let mut first = at;
                    let mut k = at;
                    while k > 0 {
                        k -= 1;
                        match sibs[k] {
                            El::Ws { .. } => {}
                            El::Node(c) if self.nodes[c].kind == K::Comment => first = k,
                            _ => break,
                        }
                    }
                    let mut last = at;
                    let mut k = at;
                    while k + 1 < sibs.len() {
                        k += 1;
                        match sibs[k] {
                            El::Ws { .. } => {}
                            El::Node(c) if self.nodes[c].kind == K::Comment => last = k,
                            _ => break,
                        }
                    }
                    out.extend(expand_to_whole_line(text, self.range(sibs[first]).start..self.range(sibs[last]).end, true));
                }
                // BlockCommentSelectioner.
                let body = &text[r.clone()];
                if body.starts_with("/*") && body.ends_with("*/") && body.len() >= 4 {
                    out.push(r.start + 2..r.end - 2);
                }
                out.extend(natural_language(text, r.clone(), caret));
            }
            Some(K::KDoc) => {
                out.extend(natural_language(text, r.clone(), caret));
                out.extend(expand_to_whole_line(text, r.clone(), true));
            }
            Some(K::Indices) => out.extend(self.base_select(e, caret)),
            Some(K::Call) => {
                // KotlinCallExpressionWithLambdaSelectioner.
                let El::Node(i) = e else { unreachable!() };
                let kids = &self.nodes[i].children;
                if kids.iter().any(|&c| self.nodes[c].kind == K::LambdaArgument) {
                    if let Some(&args) = kids.iter().find(|&&c| self.nodes[c].kind == K::ArgList) {
                        out.push(r.start..self.nodes[args].range.end);
                    }
                }
            }
            Some(K::DotQualified) => {
                // KotlinInvokedExpressionSelectioner.
                let El::Node(i) = e else { unreachable!() };
                if let Some(&sel) = self.nodes[i].children.last() {
                    if self.nodes[sel].kind == K::Call {
                        if let Some(&name) = self.nodes[sel].children.first().filter(|&&c| self.nodes[c].kind == K::Expr && self.nodes[c].children.is_empty()) {
                            out.push(r.start..self.nodes[name].range.end);
                        }
                    }
                }
            }
            Some(K::Return) => {
                let El::Node(i) = e else { unreachable!() };
                if let Some(&q) = self.nodes[i].children.iter().find(|&&c| self.nodes[c].kind == K::Container) {
                    out.push(r.start..self.nodes[q].range.end);
                }
            }
            Some(K::ParamList | K::ArgList | K::TypeParamList | K::TypeArgList) => {
                // KotlinListSelectioner.
                let El::Node(i) = e else { unreachable!() };
                let kids = &self.nodes[i].children;
                let open = kids.iter().find(|&&c| matches!(self.nodes[c].ts, "(" | "<") && self.nodes[c].kind == K::Token);
                let close = kids.iter().rev().find(|&&c| matches!(self.nodes[c].ts, ")" | ">") && self.nodes[c].kind == K::Token);
                if let (Some(&o), Some(&c)) = (open, close) {
                    let (o, c) = (self.nodes[o].range.clone(), self.nodes[c].range.clone());
                    out.push(o.start + 1..c.start);
                    if matches!(kind, Some(K::TypeParamList | K::TypeArgList)) {
                        out.push(o.start..c.end);
                    }
                }
            }
            Some(K::StringTemplate) => {
                let El::Node(i) = e else { unreachable!() };
                let kids = &self.nodes[i].children;
                if let (Some(&f), Some(&l)) = (kids.first(), kids.last()) {
                    out.push(self.nodes[f].range.start..self.nodes[l].range.end);
                }
            }
            Some(K::SuperTypeList) => {
                // KotlinSuperTypeSelectioner: from the class's `:`.
                if !self.has_ancestor(e, |n| n.kind == K::ObjectDecl) {
                    if let Some(p) = parent.filter(|&p| self.nodes[p].ts == "class_declaration") {
                        if let Some(&colon) = self.nodes[p].children.iter().find(|&&c| self.nodes[c].ts == ":" && self.nodes[c].kind == K::Token) {
                            out.push(self.nodes[colon].range.start..r.end);
                        }
                    }
                }
            }
            Some(K::TypeRef) => {
                // KotlinTypeSelectioner: a declaration's type, from its `:`.
                let no_object = !self.has_ancestor(e, |n| matches!(n.kind, K::ObjectDecl | K::Parameter));
                if let Some(p) = parent.filter(|&p| no_object && matches!(self.nodes[p].ts, "function_declaration" | "property_declaration" | "getter")) {
                    let kids = &self.nodes[p].children;
                    let at = kids.iter().position(|&c| El::Node(c) == e).unwrap_or(0);
                    if at > 0 && self.nodes[kids[at - 1]].ts == ":" && self.nodes[kids[at - 1]].kind == K::Token {
                        out.push(self.nodes[kids[at - 1]].range.start..r.end);
                    }
                }
            }
            _ => {}
        }
        // KotlinEscapedIdentifierSelectioner.
        if kind == Some(K::Expr) && matches!(ts, "simple_identifier" | "type_identifier") {
            let body = &text[r.clone()];
            if body.len() > 2 && body.starts_with('`') && body.ends_with('`') {
                out.push(r.start + 1..r.end - 1);
            }
        }
        // KotlinDeclarationSelectioner.
        if matches!(kind, Some(K::Decl | K::Destructuring | K::Parameter | K::ObjectDecl | K::FunctionLiteral)) {
            out.extend(self.declaration(e, caret));
        }
        // KotlinCodeBlockSelectioner.
        if block_like(kind) || (is_brace && block_like(parent_kind)) {
            let block = if block_like(kind) { e } else { El::Node(parent.unwrap()) };
            let El::Node(b) = block else { unreachable!() };
            let sibs = self.siblings_of(b);
            let start = sibs
                .iter()
                .skip_while(|s| !self.is_token(**s, "{"))
                .skip(1)
                .find(|s| !self.is_ws(**s))
                .map_or(self.nodes[b].range.start, |s| self.range(*s).start);
            let end = sibs
                .iter()
                .rev()
                .skip_while(|s| !self.is_token(**s, "}"))
                .skip(1)
                .find(|s| !self.is_ws(**s))
                .map_or(self.nodes[b].range.end, |s| self.range(*s).end);
            if end > start {
                out.extend(expand_to_whole_line(text, start..end, true));
            }
            out.extend(expand_to_whole_line(text, self.nodes[b].range.clone(), true));
        }
        // KotlinClassMemberSelectioner.
        if parent_kind == Some(K::ClassBody) {
            let p = parent.unwrap();
            let sibs = self.siblings_of(p);
            let first = sibs.iter().skip(1).find(|s| !self.is_ws(**s)).or(sibs.first());
            let last = sibs.iter().rev().skip(1).find(|s| !self.is_ws(**s)).or(sibs.last());
            if let (Some(f), Some(l)) = (first, last) {
                let (s, en) = (self.range(*f).start, self.range(*l).end);
                if s < en {
                    out.extend(expand_to_whole_lines_with_blanks(text, s..en));
                }
            }
        }
        // KotlinStatementGroupSelectioner.
        let statement_like = matches!(kind, Some(K::Comment | K::WhenEntry | K::ParamList)) || (matches!(e, El::Node(_)) && !matches!(kind, Some(K::Token | K::KDoc | K::Other | K::Container)));
        if statement_like && matches!(parent_kind, Some(K::Block | K::When | K::FunctionLiteral)) {
            out.extend(self.statement_group(e));
        }
        out
    }

    fn is_token(&self, e: El, t: &str) -> bool {
        matches!(e, El::Node(i) if self.nodes[i].kind == K::Token && self.nodes[i].ts == t)
    }

    fn has_ancestor(&self, e: El, f: impl Fn(&N) -> bool) -> bool {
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
    fn base_select(&self, e: El, caret: usize) -> Vec<Range<usize>> {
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
    fn add_word(&self, caret: usize, out: &mut Vec<Range<usize>>) {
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

    /// `KotlinDeclarationSelectioner`.
    fn declaration(&self, e: El, caret: usize) -> Vec<Range<usize>> {
        let text = self.text;
        let El::Node(i) = e else { return Vec::new() };
        let n = &self.nodes[i];
        let mut out = Vec::new();
        if n.kind == K::Destructuring {
            let lpar = n.children.iter().find(|&&c| self.nodes[c].ts == "(" && self.nodes[c].kind == K::Token);
            let rpar = n.children.iter().find(|&&c| self.nodes[c].ts == ")" && self.nodes[c].kind == K::Token);
            if let (Some(&l), Some(&r)) = (lpar, rpar) {
                let (l, r) = (self.nodes[l].range.clone(), self.nodes[r].range.clone());
                out.extend(expand_to_whole_line(text, l.end..r.start, true));
                out.extend(expand_to_whole_line(text, l.start..r.end, true));
            }
            return out;
        }
        let comment = |c: usize| matches!(self.nodes[c].kind, K::Comment | K::KDoc);
        let (Some(&first_child), Some(&last_child)) = (n.children.first(), n.children.last()) else {
            return expand_to_whole_line(text, n.range.clone(), true);
        };
        let first_comment = n.children.iter().copied().find(|&c| comment(c));
        let first_non_comment = n.children.iter().copied().find(|&c| !comment(c)).unwrap_or(first_child);
        let last_comment = n.children.iter().rev().copied().find(|&c| comment(c));
        let last_non_comment = n.children.iter().rev().copied().find(|&c| !comment(c)).unwrap_or(last_child);
        if let Some(fc) = first_comment.filter(|&fc| caret <= self.nodes[fc].range.start) {
            out.extend(expand_to_whole_line(text, self.nodes[fc].range.clone(), true));
        }
        if first_comment.is_some() || last_comment.is_some() {
            let start = first_comment.map_or(usize::MAX, |c| self.nodes[c].range.start).min(self.nodes[last_non_comment].range.start);
            let end = last_comment.map_or(0, |c| self.nodes[c].range.end).max(self.nodes[last_non_comment].range.end);
            out.extend(expand_to_whole_line(text, start..end, true));
        }
        if first_non_comment != first_child || last_non_comment != last_child {
            out.extend(expand_to_whole_line(text, self.nodes[first_non_comment].range.start..self.nodes[last_non_comment].range.end, true));
        }
        out.extend(expand_to_whole_line(text, n.range.clone(), true));
        out
    }

    /// `KotlinStatementGroupSelectioner`: the statements around `e` up to a
    /// brace or a blank line.
    fn statement_group(&self, e: El) -> Vec<Range<usize>> {
        let text = self.text;
        let Some(parent) = self.parent(e) else { return Vec::new() };
        let sibs = self.siblings_of(parent);
        let Some(at) = sibs.iter().position(|s| *s == e) else { return Vec::new() };
        let line = |o: usize| text[..o].matches('\n').count();
        let blank = |s: El| self.is_ws(s) && text[self.range(s)].matches('\n').count() > 1;
        let start = (0..at)
            .rev()
            .find(|&k| self.is_token(sibs[k], "{") || blank(sibs[k]) || (self.is_token(sibs[k], "->") && line(self.range(e).start) != line(self.range(sibs[k]).start)))
            .and_then(|k| sibs[k + 1..].iter().find(|s| !self.is_ws(**s)))
            .or(sibs.first())
            .map(|s| self.range(*s).start);
        let end = (at + 1..sibs.len())
            .find(|&k| self.is_token(sibs[k], "}") || blank(sibs[k]))
            .and_then(|k| sibs[..k].iter().rev().find(|s| !self.is_ws(**s)))
            .or(sibs.last())
            .map(|s| self.range(*s).end);
        match (start, end) {
            (Some(s), Some(en)) if s <= en => expand_to_whole_line(text, s..en, true),
            _ => Vec::new(),
        }
    }
}

/// `ExtendWordSelectionHandlerBase.select` for a range: the whole lines
/// when it fills them, or, for one over several lines, up to the line
/// edges it's at.
fn base_select_range(text: &str, r: Range<usize>) -> Vec<Range<usize>> {
    let ranges = expand_to_whole_line(text, r.clone(), true);
    if ranges.len() == 1 && ranges[0] == r {
        return expand_to_whole_line(text, r, false);
    }
    ranges
}

/// `ExtendWordSelectionHandlerBase.expandToWholeLine`.
fn expand_to_whole_line(text: &str, r: Range<usize>, symmetric: bool) -> Vec<Range<usize>> {
    let mut out = Vec::new();
    if !text[r.clone()].contains('\n') {
        out.push(r.clone());
    }
    out.push(expanded_range(text, r.clone(), symmetric).unwrap_or(r));
    out
}

fn expanded_range(text: &str, r: Range<usize>, symmetric: bool) -> Option<Range<usize>> {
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
fn expand_to_whole_lines_with_blanks(text: &str, r: Range<usize>) -> Vec<Range<usize>> {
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
fn natural_language(text: &str, el: Range<usize>, caret: usize) -> Vec<Range<usize>> {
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
fn word_range(text: &str, caret: usize, part: impl Fn(char) -> bool) -> Option<Range<usize>> {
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

fn is_natural(c: char) -> bool {
    c.is_whitespace() || c.is_alphanumeric() || "().,:;!?$@%\"'<>[]_".contains(c)
}

/// `NaturalLanguageTextSelectioner.expandSelection`, on the element's
/// characters (`start`, `end` and the result are indices in `chars`).
fn expand_natural(chars: &[(usize, char)], el: Range<usize>, start: usize, end: usize) -> Option<(usize, usize)> {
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
mod tests {
    use super::*;

    /// `<caret>`, `<selection>` and `</selection>` taken out: the text, the
    /// caret and the selection.
    fn parse_case(marked: &str) -> (String, usize, Range<usize>) {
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

    fn steps(marked: &str) -> Vec<String> {
        let (text, caret, mut sel) = parse_case(marked);
        let tree = crate::index::symbols::parse(crate::index::lang::Lang::Kotlin, &text).unwrap();
        let mut out = Vec::new();
        while let Some(next) = extend(&tree, &text, sel.clone(), caret) {
            out.push(text[next.clone()].to_owned());
            sel = next;
            if out.len() > 30 {
                break;
            }
        }
        out
    }

    /// Runs IntelliJ's word selection test directories (`0.kt` with the
    /// caret, `1.kt`… with each step's selection) under `KT_WS_DIR`.
    #[test]
    #[ignore]
    fn intellij_test_data() {
        let dir = std::path::PathBuf::from(std::env::var("KT_WS_DIR").unwrap());
        let mut names: Vec<_> = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
        names.sort();
        let (mut pass, mut fail) = (0, 0);
        for name in names {
            let read = |i: usize| std::fs::read_to_string(dir.join(&name).join(format!("{i}.kt"))).ok();
            let (text, caret, mut sel) = parse_case(&read(0).unwrap());
            let tree = crate::index::symbols::parse(crate::index::lang::Lang::Kotlin, &text).unwrap();
            let mut ok = true;
            for i in 1.. {
                let Some(expected) = read(i) else { break };
                let (_, _, want) = parse_case(&expected);
                let got = extend(&tree, &text, sel.clone(), caret).unwrap_or(sel.clone());
                if got != want {
                    println!("FAIL {name} step {i}: got {:?}\n  want {:?}", &text[got.clone()], &text[want.clone()]);
                    ok = false;
                    break;
                }
                sel = got;
            }
            if ok {
                pass += 1;
                println!("ok   {name}");
            } else {
                fail += 1;
            }
        }
        println!("{pass} passed, {fail} failed");
    }

    /// Cases from IntelliJ's Kotlin word selection tests (`testData/wordSelection`).
    #[test]
    fn intellij_cases() {
        let cases: &[(&str, &[&str])] = &[
            // InvokedExpression
            ("fun foo() {\n    val bar = 1\n    <caret>bar.and(1.and(1)).and(1)\n}\n", &["bar", "bar.and", "bar.and(1.and(1))", "bar.and(1.and(1)).and", "bar.and(1.and(1)).and(1)"]),
            // IfBody
            ("fun foo() {\n    if (a) {\n        <caret>f()\n        g()\n    }\n}", &["f", "f()", "        f()\n", "        f()\n        g()\n", "{\n        f()\n        g()\n    }", "    if (a) {\n        f()\n        g()\n    }\n"]),
            // LambdaArgument1
            ("fun foo() {\n    fo<caret>o(1, 2) {\n        1\n    }\n}", &["foo", "foo(1, 2)", "    foo(1, 2) {\n        1\n    }\n"]),
            // ClassMember4
            ("class C {\n\n    constructor()\n\n    init {\n    }\n\n    fun foo() {\n    }\n\n    // comment\n    <caret>val bar = 1\n\n}", &["val", "val bar = 1", "    val bar = 1\n", "    // comment\n    val bar = 1\n", "    constructor()\n\n    init {\n    }\n\n    fun foo() {\n    }\n\n    // comment\n    val bar = 1\n", "    constructor()\n\n    init {\n    }\n\n    fun foo() {\n    }\n\n    // comment\n    val bar = 1\n\n", "{\n\n    constructor()\n\n    init {\n    }\n\n    fun foo() {\n    }\n\n    // comment\n    val bar = 1\n\n}"]),
            // CommentForStatements
            ("fun test() {\n    x()\n\n    // <caret>comment for several lines\n    foo()\n    bar()\n\n    y()\n}", &["comment", "comment for several lines", "// comment for several lines", "    // comment for several lines\n", "    // comment for several lines\n    foo()\n    bar()\n", "    x()\n\n    // comment for several lines\n    foo()\n    bar()\n\n    y()\n"]),
            // DeclarationWithComment3
            ("val s3: String\n    get() = /* before */ <caret>TODO(\"not implemented\") // after", &["TODO", "TODO(\"not implemented\")", "/* before */ TODO(\"not implemented\") // after", "get() = /* before */ TODO(\"not implemented\") // after"]),
            // FunctionWithLineCommentAfter
            ("fun a() : <caret>Int {} // fun a\n\nfun b() : Short {\n    f()\n}\n", &["Int", ": Int", "fun a() : Int {}", "fun a() : Int {} // fun a", "fun a() : Int {} // fun a\n"]),
            // TemplateStringLiteral3
            ("val v = \"aaa ${<caret>x + y} bbb\"", &["x", "x + y", "${x + y}", "aaa ${x + y} bbb", "\"aaa ${x + y} bbb\""]),
            // DocCommentTagText
            ("/**\n * Doc comment\n * @param a The descr<caret>iption of a.\n */\nfun foo(a: Int) {\n}", &["description", "The description of a.", "@param a The description of a."]),
            // WhenEntries
            ("fun main(args : Array<String>) {\n    for (i in 1..100) {\n        when {\n            i%3 == 0 -> {print(\"Fizz\"); continue;}\n            i%5 == 0 -> {print(\"Buzz\"); continue;}\n\n            (i%3 != 0 && i%5 != 0) -> {print(i); <selection>continue;}<caret></selection>\n            else -> println()\n        }\n    }\n}\n\nfun foo() : Unit {\n    println() {\n        println()\n\n\n        println()\n        println()\n    }\n\n    println(array(1, 2, 3))\n    println()\n}", &["{print(i); continue;}", "(i%3 != 0 && i%5 != 0) -> {print(i); continue;}", "            (i%3 != 0 && i%5 != 0) -> {print(i); continue;}\n", "            (i%3 != 0 && i%5 != 0) -> {print(i); continue;}\n            else -> println()\n", "            i%3 == 0 -> {print(\"Fizz\"); continue;}\n            i%5 == 0 -> {print(\"Buzz\"); continue;}\n\n            (i%3 != 0 && i%5 != 0) -> {print(i); continue;}\n            else -> println()\n", "        when {\n            i%3 == 0 -> {print(\"Fizz\"); continue;}\n            i%5 == 0 -> {print(\"Buzz\"); continue;}\n\n            (i%3 != 0 && i%5 != 0) -> {print(i); continue;}\n            else -> println()\n        }\n"]),
            // ValueParametersInLambda3
            ("fun foo(f: (Int) -> Int) {}\n\nfun test() {\n    foo { it ->\n        <caret>it + 1\n\n        it + 1\n    }\n}", &["it", "it + 1", "        it + 1\n", "        it + 1\n\n        it + 1\n", "{ it ->\n        it + 1\n\n        it + 1\n    }"]),
            // KT13675
            ("fun f(): List<AAA<caret>>{}", &["AAA", "<AAA>", "List<AAA>", ": List<AAA>", "fun f(): List<AAA>{}"]),
            // LabeledReturn
            ("fun test(list: List<Int>) {\n    list.mapNotNull {\n        if (it == 0) {\n            <caret>return@mapNotNull null\n        }\n        it\n    }\n}", &["return", "return@mapNotNull", "return@mapNotNull null"]),
            // Class
            ("class SimpleClass {\n    <caret>\n}", &["    ", "    \n", "{\n    \n}"]),
            // DeclarationWithDocComment
            ("class C {\n    fun foo() {\n    }\n\n<caret>    /**\n     * comment\n     */\n    fun bar() {\n    }\n\n    fun baz() {\n    }\n}", &["    ", "    /**\n     * comment\n     */\n", "    /**\n     * comment\n     */\n    fun bar() {\n    }\n"]),
            // DefiningMultipleSuperClass
            ("class Foo : Bar(), <caret>Bar2<Bar3>?, Bar4 {\n}", &["Bar2", "Bar2<Bar3>", "Bar2<Bar3>?", "Bar(), Bar2<Bar3>?, Bar4", ": Bar(), Bar2<Bar3>?, Bar4", "class Foo : Bar(), Bar2<Bar3>?, Bar4 {\n}"]),
            // MultiDeclaration
            ("fun f() {\n    val (a<caret>, b) = 1 to 2\n}", &["a", "a, b", "(a, b)", "val (a, b) = 1 to 2"]),
            // EscapedIdentifier
            ("fun `my <caret>function`() {\n}", &["function", "my function", "`my function`"]),
        ];
        for (marked, want) in cases {
            let got = steps(marked);
            assert_eq!(&got[..want.len().min(got.len())], *want, "{marked}");
        }
    }

    #[test]
    fn grows_like_intellij() {
        assert_eq!(steps("fun f() {\n    val user = api.<caret>fetch(id) ?: return null\n}\n")[..3], ["fetch", "fetch(id)", "api.fetch(id)"]);
    }
}
