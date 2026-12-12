//! Extend Selection (Ctrl+W) for Java, as IntelliJ's: the tree-sitter tree
//! in the shape of Java's PSI (`a.b()` is a call of the reference `a.b`,
//! a class's braces are the class's own, a switch's labels and statements
//! one block, comments above a member belong to it), and the selectioners
//! of `java-frontback-impl/.../wordSelection` on it, walked as
//! [super::select_word::extend_with] does.

use std::ops::Range;

use tree_sitter::{Node, Tree};

use super::select_word::{
    base_select_range, expand_to_whole_line, expand_to_whole_lines_with_blanks, extend_with, is_ident, natural_language, El, ROOT,
};

type Psi<'t> = super::select_word::Psi<'t, K>;

/// The next larger selection around `sel`, the caret staying at `caret`;
/// none when the whole text is selected.
pub fn extend(tree: &Tree, text: &str, sel: Range<usize>, caret: usize) -> Option<Range<usize>> {
    let psi = Psi::build(tree, text);
    extend_with(&psi, sel, caret, |psi, e, caret| psi.candidates(e, caret))
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum K {
    File,
    /// A punctuation token.
    Token,
    Keyword,
    Ident,
    /// A string or text block literal's token.
    StringToken,
    Comment,
    DocComment,
    Class,
    AnonymousClass,
    Method,
    Field,
    ClassInitializer,
    Parameter,
    ParamList,
    RecordHeader,
    ExprList,
    CodeBlock,
    BlockStatement,
    Statement,
    If,
    For,
    Switch,
    SwitchLabel,
    Try,
    MethodCall,
    /// A reference: `a`, `a.b`, `List<String>`.
    Ref,
    TypeCast,
    ArrayInitializer,
    Modifiers,
    TypeElement,
    Other,
}

fn is_statement(k: K) -> bool {
    matches!(k, K::Statement | K::BlockStatement | K::If | K::For | K::Switch | K::SwitchLabel | K::Try)
}

fn is_java_token(k: K) -> bool {
    matches!(k, K::Token | K::Keyword | K::Ident | K::StringToken)
}

/// Statements' parents: a block's statements are statements.
const STATEMENT_PARENTS: &[&str] = &["block", "if_statement", "for_statement", "enhanced_for_statement", "while_statement", "do_statement", "labeled_statement", "switch_block_statement_group", "constructor_body"];

impl<'t> Psi<'t> {
    fn build(tree: &Tree, text: &'t str) -> Self {
        let mut psi = Psi::new(text, K::File);
        psi.children_of(tree.root_node(), ROOT);
        psi.bind_comments(ROOT);
        psi.finish();
        psi
    }

    fn add(&mut self, kind: K, range: Range<usize>, ts: &'static str, parent: usize) -> usize {
        if is_java_token(kind) || matches!(kind, K::Comment | K::DocComment) {
            self.lexeme(range.clone());
        }
        self.push(kind, range, ts, parent)
    }

    fn children_of(&mut self, n: Node, parent: usize) {
        let mut c = n.walk();
        let kids: Vec<(Node, Option<&'static str>)> = n.children(&mut c).enumerate().map(|(i, k)| (k, n.field_name_for_child(i as u32))).collect();
        for (k, field) in kids {
            self.node(k, field, parent);
        }
    }

    fn node(&mut self, n: Node, field: Option<&str>, parent: usize) {
        let text = self.text;
        let r = n.byte_range();
        if r.end > text.len() || !text.is_char_boundary(r.start) || !text.is_char_boundary(r.end) || r.is_empty() {
            return;
        }
        let kind = n.kind();
        let ts_parent = n.parent().map(|p| p.kind()).unwrap_or("");
        if !n.is_named() {
            if text[r.clone()].trim().is_empty() {
                return;
            }
            let k = if kind.chars().all(|c| c.is_ascii_alphabetic()) { K::Keyword } else { K::Token };
            self.add(k, r, kind, parent);
            return;
        }
        match kind {
            "line_comment" => {
                self.add(K::Comment, r, kind, parent);
            }
            "block_comment" => {
                let doc = text[r.clone()].starts_with("/**") && r.len() > 4;
                self.add(if doc { K::DocComment } else { K::Comment }, r, kind, parent);
            }
            "identifier" => {
                // A name in an expression is a reference to it.
                let declares = matches!(field, Some("name" | "field")) || matches!(ts_parent, "labeled_statement" | "break_statement" | "continue_statement" | "inferred_parameters" | "lambda_expression" | "package_declaration" | "scoped_identifier" | "import_declaration" | "enhanced_for_statement" | "catch_formal_parameter" | "formal_parameter" | "spread_parameter" | "enum_constant");
                if declares {
                    self.add(K::Ident, r, kind, parent);
                } else {
                    let rf = self.add(K::Ref, r.clone(), "reference", parent);
                    self.add(K::Ident, r, kind, rf);
                }
            }
            "this" | "super" | "true" | "false" | "null_literal" => {
                let e = self.add(K::Other, r.clone(), kind, parent);
                self.add(K::Keyword, r, kind, e);
            }
            "type_identifier" => {
                if ts_parent == "generic_type" || ts_parent == "scoped_type_identifier" {
                    self.add(K::Ident, r, kind, parent);
                } else {
                    let wrap = !matches!(ts_parent, "object_creation_expression" | "superclass" | "type_list" | "throws" | "class_literal" | "annotation" | "marker_annotation" | "type_parameter");
                    let at = if wrap { self.add(K::TypeElement, r.clone(), "type", parent) } else { parent };
                    let rf = self.add(K::Ref, r.clone(), "reference", at);
                    self.add(K::Ident, r, kind, rf);
                }
            }
            "generic_type" | "scoped_type_identifier" => {
                let wrap = !matches!(ts_parent, "object_creation_expression" | "superclass" | "type_list" | "throws" | "generic_type" | "scoped_type_identifier");
                let at = if wrap { self.add(K::TypeElement, r.clone(), "type", parent) } else { parent };
                let rf = self.add(K::Ref, r, "reference", at);
                self.children_of(n, rf);
            }
            "integral_type" | "floating_point_type" | "boolean_type" | "void_type" | "array_type" => {
                let t = self.add(K::TypeElement, r, "type", parent);
                if n.child_count() == 0 {
                    let rr = n.byte_range();
                    self.add(K::Keyword, rr, kind, t);
                } else {
                    self.children_of(n, t);
                }
            }
            "string_literal" | "character_literal" => {
                let e = self.add(K::Other, r.clone(), "literal", parent);
                self.add(K::StringToken, r, kind, e);
                // The highlighter's lexemes: escapes apart.
                let mut c = n.walk();
                let escapes: Vec<Range<usize>> = n.children(&mut c).filter(|k| k.kind() == "escape_sequence").map(|k| k.byte_range()).collect();
                for esc in escapes {
                    self.lexeme(esc);
                }
            }
            "class_declaration" | "interface_declaration" | "enum_declaration" | "record_declaration" | "annotation_type_declaration" => {
                let in_block = matches!(ts_parent, "block" | "switch_block_statement_group" | "constructor_body");
                let at = if in_block { self.add(K::Statement, r.clone(), "declaration_statement", parent) } else { parent };
                let c = self.add(K::Class, r, kind, at);
                self.class_children(n, c);
            }
            "object_creation_expression" => {
                let e = self.add(K::Other, r, kind, parent);
                let mut c = n.walk();
                let kids: Vec<(Node, Option<&'static str>)> = n.children(&mut c).enumerate().map(|(i, k)| (k, n.field_name_for_child(i as u32))).collect();
                if let Some(body) = kids.iter().position(|(k, _)| k.kind() == "class_body") {
                    // `new T(args) { … }`: the anonymous class is `T(args) { … }`.
                    let from = kids.iter().position(|(_, f)| *f == Some("type")).unwrap_or(body);
                    for (k, f) in &kids[..from] {
                        self.node(*k, *f, e);
                    }
                    let a = self.add(K::AnonymousClass, kids[from].0.start_byte()..kids[body].0.end_byte(), "anonymous_class", e);
                    for (k, f) in &kids[from..body] {
                        self.node(*k, *f, a);
                    }
                    self.class_children(kids[body].0, a);
                    for (k, f) in &kids[body + 1..] {
                        self.node(*k, *f, e);
                    }
                } else {
                    for (k, f) in kids {
                        self.node(k, f, e);
                    }
                }
            }
            "method_declaration" | "constructor_declaration" | "compact_constructor_declaration" | "annotation_type_element_declaration" => {
                let m = self.add(K::Method, r, kind, parent);
                self.children_of(n, m);
            }
            "field_declaration" | "constant_declaration" => {
                let f = self.add(K::Field, r, kind, parent);
                self.flat_declarators(n, f);
            }
            "local_variable_declaration" => {
                let s = self.add(K::Statement, r.clone(), "declaration_statement", parent);
                let v = self.add(K::Other, r, "local_variable", s);
                self.flat_declarators(n, v);
            }
            "formal_parameters" if ts_parent == "record_declaration" => self.wrapped(n, K::RecordHeader, parent),
            "formal_parameters" | "inferred_parameters" => self.wrapped(n, K::ParamList, parent),
            "formal_parameter" | "spread_parameter" | "catch_formal_parameter" | "receiver_parameter" => self.wrapped(n, K::Parameter, parent),
            "argument_list" => self.wrapped(n, K::ExprList, parent),
            "array_initializer" | "element_value_array_initializer" => self.wrapped(n, K::ArrayInitializer, parent),
            "modifiers" => self.wrapped(n, K::Modifiers, parent),
            "constructor_body" => self.wrapped(n, K::CodeBlock, parent),
            "block" => {
                if ts_parent == "class_body" || ts_parent == "enum_body_declarations" {
                    let i = self.add(K::ClassInitializer, r, "initializer", parent);
                    self.wrapped(n, K::CodeBlock, i);
                } else if STATEMENT_PARENTS.contains(&ts_parent) {
                    let s = self.add(K::BlockStatement, r, "block_statement", parent);
                    self.wrapped(n, K::CodeBlock, s);
                } else {
                    self.wrapped(n, K::CodeBlock, parent);
                }
            }
            "static_initializer" => self.wrapped(n, K::ClassInitializer, parent),
            "if_statement" => self.flat_condition(n, K::If, parent),
            "while_statement" | "do_statement" | "synchronized_statement" => self.flat_condition(n, K::Statement, parent),
            "for_statement" => self.wrapped(n, K::For, parent),
            "enhanced_for_statement" => self.foreach(n, parent),
            "try_statement" | "try_with_resources_statement" => self.wrapped(n, K::Try, parent),
            "finally_clause" => self.children_of(n, parent),
            "catch_clause" => self.wrapped(n, K::Other, parent),
            "switch_expression" | "switch_statement" => {
                let stmt = STATEMENT_PARENTS.contains(&ts_parent);
                self.flat_condition(n, if stmt { K::Switch } else { K::Other }, parent);
            }
            "switch_block" => self.switch_block(n, parent),
            "method_invocation" => self.call(n, parent),
            "field_access" => self.wrapped(n, K::Ref, parent),
            "cast_expression" => self.wrapped(n, K::TypeCast, parent),
            "expression_statement" | "return_statement" | "break_statement" | "continue_statement" | "throw_statement" | "yield_statement" | "assert_statement" | "labeled_statement" | "empty_statement" | "local_class_declaration" => {
                self.wrapped(n, K::Statement, parent)
            }
            "variable_declarator" => self.children_of(n, parent),
            "ERROR" => {
                // tree-sitter gives up on an unclosed string; Java's lexer
                // ends it at the line end (a text block at the file end).
                let e = self.add(K::Other, r, kind, parent);
                let mut c = n.walk();
                let kids: Vec<(Node, Option<&'static str>)> = n.children(&mut c).enumerate().map(|(i, k)| (k, n.field_name_for_child(i as u32))).collect();
                let mut skip_to = 0;
                for (k, f) in kids {
                    if k.start_byte() < skip_to {
                        continue;
                    }
                    if !k.is_named() && matches!(k.kind(), "\"" | "\"\"\"") {
                        let s = k.start_byte();
                        let end = if k.kind() == "\"" { text[s..].find('\n').map_or(text.len(), |i| s + i) } else { text.len() };
                        let lit = self.add(K::Other, s..end, "literal", e);
                        self.add(K::StringToken, s..end, "string_literal", lit);
                        skip_to = end;
                        continue;
                    }
                    self.node(k, f, e);
                }
            }
            _ => {
                if n.child_count() == 0 {
                    let e = self.add(K::Other, r.clone(), kind, parent);
                    self.add(K::Keyword, r, kind, e);
                } else {
                    self.wrapped(n, K::Other, parent);
                }
            }
        }
    }

    fn wrapped(&mut self, n: Node, kind: K, parent: usize) {
        let i = self.add(kind, n.byte_range(), n.kind(), parent);
        self.children_of(n, i);
    }

    /// A class's children, its body's braces and members its own.
    fn class_children(&mut self, n: Node, c: usize) {
        let mut cur = n.walk();
        let kids: Vec<(Node, Option<&'static str>)> = n.children(&mut cur).enumerate().map(|(i, k)| (k, n.field_name_for_child(i as u32))).collect();
        for (k, f) in kids {
            match k.kind() {
                "class_body" | "interface_body" | "enum_body" | "annotation_type_body" | "enum_body_declarations" => self.class_children(k, c),
                "formal_parameters" if n.kind() == "record_declaration" => self.wrapped(k, K::RecordHeader, c),
                _ => self.node(k, f, c),
            }
        }
    }

    /// A field's or local variable's declarator flattened into it.
    fn flat_declarators(&mut self, n: Node, into: usize) {
        self.children_of(n, into);
    }

    /// `if (c) …`: the parentheses are the statement's own.
    fn flat_condition(&mut self, n: Node, kind: K, parent: usize) {
        let i = self.add(kind, n.byte_range(), n.kind(), parent);
        let mut cur = n.walk();
        let kids: Vec<(Node, Option<&'static str>)> = n.children(&mut cur).enumerate().map(|(j, k)| (k, n.field_name_for_child(j as u32))).collect();
        for (k, f) in kids {
            if k.kind() == "parenthesized_expression" && f == Some("condition") {
                self.children_of(k, i);
            } else {
                self.node(k, f, i);
            }
        }
    }

    /// `for (T x : xs)`: `T x` is a parameter.
    fn foreach(&mut self, n: Node, parent: usize) {
        let i = self.add(K::For, n.byte_range(), n.kind(), parent);
        let mut cur = n.walk();
        let kids: Vec<(Node, Option<&'static str>)> = n.children(&mut cur).enumerate().map(|(j, k)| (k, n.field_name_for_child(j as u32))).collect();
        let open = kids.iter().position(|(k, _)| k.kind() == "(");
        let name = kids.iter().position(|(_, f)| *f == Some("name"));
        let (Some(open), Some(name)) = (open, name) else {
            for (k, f) in kids {
                self.node(k, f, i);
            }
            return;
        };
        for (j, (k, f)) in kids.iter().enumerate() {
            if j == open + 1 {
                let p = self.add(K::Parameter, k.start_byte()..kids[name].0.end_byte(), "parameter", i);
                for (k, f) in &kids[open + 1..=name] {
                    self.node(*k, *f, p);
                }
            }
            if (open + 1..=name).contains(&j) {
                continue;
            }
            self.node(*k, *f, i);
        }
    }

    /// A switch's block: its labels (`case 1:`) and statements, one flat
    /// list.
    fn switch_block(&mut self, n: Node, parent: usize) {
        let b = self.add(K::CodeBlock, n.byte_range(), "switch_block", parent);
        let mut cur = n.walk();
        let kids: Vec<Node> = n.children(&mut cur).collect();
        for k in kids {
            if k.kind() != "switch_block_statement_group" {
                self.node(k, None, b);
                continue;
            }
            let mut c2 = k.walk();
            let inner: Vec<(Node, Option<&'static str>)> = k.children(&mut c2).enumerate().map(|(j, x)| (x, k.field_name_for_child(j as u32))).collect();
            let mut j = 0;
            while j < inner.len() {
                let (x, f) = inner[j];
                if x.kind() == "switch_label" {
                    let colon = inner.get(j + 1).filter(|(c, _)| c.kind() == ":" || c.kind() == "->");
                    let end = colon.map_or(x.end_byte(), |(c, _)| c.end_byte());
                    let l = self.add(K::SwitchLabel, x.start_byte()..end, "switch_label", b);
                    self.children_of(x, l);
                    if let Some((c, cf)) = colon {
                        self.node(*c, *cf, l);
                        j += 1;
                    }
                } else {
                    self.node(x, f, b);
                }
                j += 1;
            }
        }
    }

    /// `a.b(c)`: a call of the reference `a.b` with the arguments `(c)`.
    fn call(&mut self, n: Node, parent: usize) {
        let call = self.add(K::MethodCall, n.byte_range(), "method_invocation", parent);
        let mut cur = n.walk();
        let kids: Vec<(Node, Option<&'static str>)> = n.children(&mut cur).enumerate().map(|(j, k)| (k, n.field_name_for_child(j as u32))).collect();
        let args = kids.iter().position(|(k, _)| k.kind() == "argument_list").unwrap_or(kids.len());
        if args > 0 {
            let rf = self.add(K::Ref, kids[0].0.start_byte()..kids[args - 1].0.end_byte(), "reference", call);
            for (k, f) in &kids[..args] {
                if *f == Some("name") {
                    self.add(K::Ident, k.byte_range(), "identifier", rf);
                } else {
                    self.node(*k, *f, rf);
                }
            }
        }
        for (k, f) in &kids[args..] {
            self.node(*k, *f, call);
        }
    }

    /// Java's comment binders: a member takes the comments on the lines
    /// right above it (a doc comment above it, whatever is between), and
    /// the ones after it on its last line.
    fn bind_comments(&mut self, i: usize) {
        let text = self.text;
        let mut j = 0;
        while j < self.nodes[i].children.len() {
            let kids = self.nodes[i].children.clone();
            let d = kids[j];
            if !matches!(self.nodes[d].kind, K::Class | K::Method | K::Field | K::ClassInitializer) {
                j += 1;
                continue;
            }
            let is_comment = |psi: &Self, c: usize| matches!(psi.nodes[c].kind, K::Comment | K::DocComment);
            let mut first = j;
            while first > 0 && is_comment(self, kids[first - 1]) {
                first -= 1;
            }
            let mut take_from = j;
            if let Some(doc) = (first..j).rev().find(|&c| self.nodes[kids[c]].kind == K::DocComment) {
                take_from = doc;
            } else {
                let mut c = j;
                while c > first {
                    let gap = &text[self.nodes[kids[c - 1]].range.end..self.nodes[kids[c]].range.start];
                    if gap.matches('\n').count() > 1 {
                        break;
                    }
                    let before_start = if c - 1 == 0 { self.nodes[i].range.start } else { self.nodes[kids[c - 2]].range.end };
                    let lead = &text[before_start..self.nodes[kids[c - 1]].range.start];
                    if !(lead.contains('\n') || (c - 1 == 0 && lead.trim().is_empty())) {
                        break;
                    }
                    c -= 1;
                    take_from = c;
                }
            }
            let mut take_to = j + 1;
            while take_to < kids.len() && is_comment(self, kids[take_to]) {
                let gap = &text[self.nodes[kids[take_to - 1]].range.end..self.nodes[kids[take_to]].range.start];
                if gap.contains('\n') {
                    break;
                }
                take_to += 1;
            }
            for &c in kids[take_from..j].iter().chain(&kids[j + 1..take_to]) {
                self.adopt(d, c);
            }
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

    fn node_kind(&self, e: El) -> Option<K> {
        self.kind(e)
    }

    fn prev_sibling(&self, e: El) -> Option<El> {
        let parent = self.parent(e)?;
        let sibs = self.siblings_of(parent);
        let i = sibs.iter().position(|s| *s == e)?;
        i.checked_sub(1).map(|i| sibs[i])
    }

    /// Every selectioner's ranges at `e`.
    fn candidates(&self, e: El, caret: usize) -> Vec<Range<usize>> {
        let text = self.text;
        let mut out = Vec::new();
        let r = self.range(e);
        let kind = self.node_kind(e);
        let parent = self.parent(e);
        let parent_kind = parent.map(|p| self.nodes[p].kind);
        let ts = match e {
            El::Node(i) => self.nodes[i].ts,
            El::Ws { .. } => "",
        };
        // WordSelectioner, with JavaBasicWordSelectionFilter.
        let filtered = match kind {
            None => false,
            Some(k) => {
                matches!(k, K::Comment | K::DocComment | K::CodeBlock | K::ArrayInitializer | K::ParamList | K::ExprList | K::BlockStatement | K::Ref | K::File)
                    || is_java_token(k)
            }
        };
        if !filtered {
            out.extend(self.base_select(e, caret));
            self.add_word(caret, &mut out);
        }
        let Some(kind) = kind else {
            out.extend(self.case_statements(e));
            return out;
        };
        let El::Node(i) = e else { unreachable!() };
        let kids = &self.nodes[i].children;
        match kind {
            // JavaWordSelectioner.
            K::Keyword | K::Ident | K::StringToken => {
                let mut words = base_select_range(text, r.clone());
                self.add_word(caret, &mut words);
                if kind == K::StringToken {
                    words.retain(|w| !(r.start < w.start && w.end <= r.end && text.as_bytes()[w.start - 1] == b'\\'));
                }
                out.extend(words);
            }
            _ => {}
        }
        // JavaTokenSelectioner.
        if matches!(kind, K::Token | K::Ident | K::StringToken) && !matches!(parent_kind, Some(K::CodeBlock | K::Class | K::AnonymousClass)) && !matches!(ts, ";" | "(") {
            out.extend(base_select_range(text, r.clone()));
        }
        match kind {
            K::Comment | K::DocComment => {
                // LineCommentSelectioner (and DocCommentSelectioner's super).
                out.extend(base_select_range(text, r.clone()));
                self.add_word(caret, &mut out);
                if let Some(p) = parent {
                    let sibs = self.siblings_of(p);
                    let at = sibs.iter().position(|s| *s == e).unwrap_or(0);
                    let is_comment = |s: &El| matches!(self.kind(*s), Some(K::Comment | K::DocComment));
                    let mut first = at;
                    let mut k = at;
                    while k > 0 {
                        k -= 1;
                        if is_comment(&sibs[k]) {
                            first = k;
                        } else if !self.is_ws(sibs[k]) {
                            break;
                        }
                    }
                    let mut last = at;
                    let mut k = at;
                    while k + 1 < sibs.len() {
                        k += 1;
                        if is_comment(&sibs[k]) {
                            last = k;
                        } else if !self.is_ws(sibs[k]) {
                            break;
                        }
                    }
                    out.extend(expand_to_whole_line(text, self.range(sibs[first]).start..self.range(sibs[last]).end, true));
                }
                let body = &text[r.clone()];
                if kind == K::Comment && body.starts_with("/*") && body.ends_with("*/") && body.len() >= 4 {
                    out.push(r.start + 2..r.end - 2);
                }
                if kind == K::DocComment {
                    out.extend(self.doc_content(r.clone()));
                }
                out.extend(natural_language(text, r.clone(), caret));
            }
            K::StringToken => out.extend(self.literal(i, caret)),
            K::Keyword if ts == "finally" => {
                // FinallyBlockSelectioner.
                if parent_kind == Some(K::Try) {
                    let sibs = &self.nodes[parent.unwrap()].children;
                    if let Some(&block) = sibs.iter().skip_while(|&&c| c != i).find(|&&c| self.nodes[c].kind == K::CodeBlock) {
                        out.push(r.start..self.nodes[block].range.end);
                    }
                }
            }
            K::For => {
                // ForStatementHeaderSelectioner.
                let open = kids.iter().find(|&&c| self.nodes[c].ts == "(");
                let close = kids.iter().find(|&&c| self.nodes[c].ts == ")");
                if let (Some(&o), Some(&c)) = (open, close) {
                    let header = self.nodes[o].range.end..self.nodes[c].range.start;
                    if header.contains(&caret) {
                        out.push(header);
                    }
                }
            }
            K::If => out.extend(self.if_statement(i, caret)),
            K::ParamList | K::ExprList | K::RecordHeader => {
                // ListSelectioner.
                let open = kids.iter().find(|&&c| self.nodes[c].ts == "(" && is_java_token(self.nodes[c].kind));
                let close = kids.iter().rev().find(|&&c| self.nodes[c].ts == ")" && is_java_token(self.nodes[c].kind));
                if let (Some(&o), Some(&c)) = (open, close) {
                    out.push(self.nodes[o].range.end..self.nodes[c].range.start);
                }
            }
            K::MethodCall => {
                // MethodCallSelectioner.
                if let Some(&rf) = kids.iter().find(|&&c| self.nodes[c].kind == K::Ref) {
                    if let Some(name) = self.reference_name(rf) {
                        out.push(self.nodes[name].range.start..r.end);
                        out.push(r.clone());
                    }
                }
            }
            K::Ref => out.extend(self.reference(i, caret)),
            K::TypeCast => {
                out.extend(expand_to_whole_line(text, r.clone(), false));
                let open = kids.iter().find(|&&c| self.nodes[c].ts == "(");
                let close = kids.iter().find(|&&c| self.nodes[c].ts == ")");
                if let (Some(&o), Some(&c)) = (open, close) {
                    out.extend(expand_to_whole_line(text, self.nodes[o].range.start..self.nodes[c].range.end, false));
                }
            }
            K::Field => out.extend(self.field(i, caret)),
            K::Class | K::AnonymousClass | K::Method => out.extend(self.method_or_class(i, caret)),
            _ => {}
        }
        // CodeBlockOrInitializerSelectioner.
        if matches!(kind, K::CodeBlock | K::ArrayInitializer | K::Class | K::AnonymousClass) {
            let sibs = self.siblings_of(i);
            let open = kids.iter().find(|&&c| self.nodes[c].ts == "{" && is_java_token(self.nodes[c].kind));
            let close = kids.iter().rev().find(|&&c| self.nodes[c].ts == "}" && is_java_token(self.nodes[c].kind));
            out.push(match (kind, open, close) {
                (K::Class | K::AnonymousClass, Some(&o), Some(&c)) => self.nodes[o].range.start..self.nodes[c].range.end,
                _ => r.clone(),
            });
            if let Some(inner) = between_braces(self, &sibs) {
                out.extend(expand_to_whole_line(text, inner, true));
            }
        }
        // StatementGroupSelectioner.
        if (is_statement(kind) || kind == K::Comment) && matches!(parent_kind, Some(K::CodeBlock | K::BlockStatement)) && kind != K::SwitchLabel {
            out.extend(self.statement_group(e));
        }
        out.extend(self.case_statements(e));
        out
    }

    /// The reference's name: its last identifier.
    fn reference_name(&self, rf: usize) -> Option<usize> {
        self.nodes[rf].children.iter().rev().copied().find(|&c| self.nodes[c].kind == K::Ident)
    }

    /// `ReferenceSelectioner`.
    fn reference(&self, i: usize, caret: usize) -> Vec<Range<usize>> {
        let text = self.text;
        let mut out = Vec::new();
        let is_ref = |e: El| self.kind(e) == Some(K::Ref);
        let mut end_el = El::Node(i);
        while is_ref(end_el) {
            match self.next_sibling(end_el) {
                Some(n) => end_el = n,
                None => break,
            }
        }
        if !is_ref(end_el) && !(self.prev_sibling(end_el).is_some_and(is_ref) && self.kind(end_el) == Some(K::ExprList)) {
            end_el = self.prev_sibling(end_el).unwrap_or(El::Node(i));
        }
        let end = self.range(end_el).end;
        let mut element = El::Node(i);
        while let El::Node(el) = element.clone() {
            if self.nodes[el].kind != K::Ref {
                break;
            }
            if let Some(name) = self.reference_name(el) {
                let start = self.nodes[name].range.start;
                out.extend(expand_to_whole_line(text, start..end, true));
                if let El::Node(en) = end_el {
                    if self.nodes[en].kind == K::Ref {
                        if let Some(end_name) = self.reference_name(en) {
                            out.extend(expand_to_whole_line(text, start..self.nodes[end_name].range.end, true));
                        }
                    }
                }
            }
            match self.nodes[el].children.first() {
                Some(&f) => element = El::Node(f),
                None => break,
            }
        }
        let range = self.range(element).start..end;
        out.push(range.clone());
        out.extend(expand_to_whole_line(text, range, true));
        if self.parent(El::Node(i)).is_some_and(|p| self.nodes[p].kind != K::Ref) {
            let next = self.next_sibling(El::Node(i));
            if next.is_some_and(|n| self.is_ws(n) || self.kind(n).is_some_and(|k| is_java_token(k) || k == K::ExprList)) {
                out.extend(self.base_select(El::Node(i), caret));
            }
        }
        out
    }

    /// `IfStatementSelectioner`.
    fn if_statement(&self, i: usize, caret: usize) -> Vec<Range<usize>> {
        let text = self.text;
        let n = &self.nodes[i];
        let mut out = expand_to_whole_line(text, n.range.clone(), false);
        let else_at = n.children.iter().position(|&c| self.nodes[c].ts == "else" && self.nodes[c].kind == K::Keyword);
        if let Some(else_at) = else_at {
            let else_kw = n.children[else_at];
            let close = n.children.iter().position(|&c| self.nodes[c].ts == ")");
            if let Some(&then) = close.and_then(|c| n.children.get(c + 1)).filter(|&&t| t != else_kw) {
                let then_range = n.range.start..self.nodes[then].range.end;
                if then_range.contains(&caret) {
                    out.extend(expand_to_whole_line(text, then_range, false));
                }
            }
            let kw = self.nodes[else_kw].range.start;
            out.extend(expand_to_whole_line(text, kw..n.range.end, false));
            if let Some(&branch) = n.children.get(else_at + 1).filter(|&&b| self.nodes[b].kind == K::If) {
                let b = &self.nodes[branch];
                let has_else = b.children.iter().any(|&c| self.nodes[c].ts == "else" && self.nodes[c].kind == K::Keyword);
                let close = b.children.iter().position(|&c| self.nodes[c].ts == ")");
                if let (true, Some(&then)) = (has_else, close.and_then(|c| b.children.get(c + 1))) {
                    out.extend(expand_to_whole_line(text, kw..self.nodes[then].range.end, false));
                }
            }
        }
        out
    }

    /// `FieldSelectioner`.
    fn field(&self, i: usize, caret: usize) -> Vec<Range<usize>> {
        let text = self.text;
        let n = &self.nodes[i];
        let mut out = self.base_select(El::Node(i), caret);
        self.add_word(caret, &mut out);
        let find = |k: K| n.children.iter().copied().find(|&c| self.nodes[c].kind == k);
        let Some(name) = find(K::Ident) else { return out };
        let name_r = self.nodes[name].range.clone();
        let eq = n.children.iter().position(|&c| self.nodes[c].ts == "=");
        let end = eq.and_then(|e| n.children.get(e + 1)).map_or(name_r.end, |&init| self.nodes[init].range.end);
        if let Some(doc) = find(K::DocComment) {
            out.extend(expand_to_whole_line(text, self.nodes[doc].range.clone(), true));
        }
        out.extend(expand_to_whole_line(text, name_r.start..end, true));
        let ty = find(K::TypeElement);
        if let Some(ty) = ty {
            out.extend(expand_to_whole_line(text, self.nodes[ty].range.start..name_r.end, true));
        }
        let mods = find(K::Modifiers).or(ty);
        if let Some(m) = mods {
            out.extend(expand_to_whole_line(text, self.nodes[m].range.start..n.range.end, true));
        }
        out.extend(expand_to_whole_line(text, n.range.clone(), true));
        out
    }

    /// `MethodOrClassSelectioner`.
    fn method_or_class(&self, i: usize, caret: usize) -> Vec<Range<usize>> {
        let text = self.text;
        let n = &self.nodes[i];
        let mut out = Vec::new();
        let sibs = self.siblings_of(i);
        if sibs.is_empty() {
            return out;
        }
        let mut first = sibs[0];
        let mut k = 1;
        if self.kind(first) == Some(K::DocComment) {
            while k < sibs.len() && self.is_ws(sibs[k]) {
                k += 1;
            }
            if k < sibs.len() {
                let range = self.range(sibs[k]).start..n.range.end;
                out.push(range.clone());
                out.extend(expand_to_whole_lines_with_blanks(text, range));
                out.extend(expand_to_whole_lines_with_blanks(text, self.range(first)));
                first = sibs[k];
                k += 1;
            }
        }
        if self.kind(first) == Some(K::Comment) {
            while k < sibs.len() && (self.is_ws(sibs[k]) || matches!(self.kind(sibs[k]), Some(K::Comment | K::DocComment))) {
                k += 1;
            }
            let last = if self.is_ws(sibs[k - 1]) { sibs[k - 2] } else { sibs[k - 1] };
            let range = self.range(first).start..self.range(last).end;
            if range.contains(&caret) {
                out.extend(expand_to_whole_lines_with_blanks(text, range));
            }
            if k < sibs.len() {
                let range = self.range(sibs[k]).start..n.range.end;
                out.push(range.clone());
                out.extend(expand_to_whole_lines_with_blanks(text, range));
            }
        }
        out.push(n.range.clone());
        out.extend(expand_to_whole_lines_with_blanks(text, n.range.clone()));
        if matches!(n.kind, K::Class | K::AnonymousClass) {
            let name = n.children.iter().find(|&&c| self.nodes[c].kind == K::Ident);
            let params = n.children.iter().find(|&&c| self.nodes[c].ts == "type_parameters");
            if let (Some(&name), Some(&params)) = (name, params) {
                out.push(self.nodes[name].range.start..self.nodes[params].range.end);
            }
            if let Some(inner) = between_braces(self, &sibs) {
                out.extend(expand_to_whole_lines_with_blanks(text, inner));
            }
        }
        if n.kind == K::AnonymousClass {
            let tokens: Vec<usize> = n.children.iter().copied().filter(|&c| is_java_token(self.nodes[c].kind) && self.nodes[c].kind != K::Ident).collect();
            if let [o, c] = tokens[..] {
                if self.nodes[o].ts == "{" && self.nodes[c].ts == "}" {
                    out.push(self.nodes[o].range.start..self.nodes[c].range.end);
                }
            }
        }
        out
    }

    /// `StatementGroupSelectioner`.
    fn statement_group(&self, e: El) -> Vec<Range<usize>> {
        let text = self.text;
        let Some(parent) = self.parent(e) else { return Vec::new() };
        let sibs = self.siblings_of(parent);
        let Some(at) = sibs.iter().position(|s| *s == e) else { return Vec::new() };
        let stop = |s: El, brace: &str| self.is_token(s, brace) || (self.is_ws(s) && text[self.range(s)].matches('\n').count() >= 2) || self.kind(s) == Some(K::SwitchLabel);
        let mut start = at;
        while start > 0 && !stop(sibs[start - 1], "{") {
            start -= 1;
        }
        while start < sibs.len() && self.is_ws(sibs[start]) {
            start += 1;
        }
        let mut end = at;
        while end + 1 < sibs.len() && !stop(sibs[end + 1], "}") {
            end += 1;
        }
        while end > 0 && self.is_ws(sibs[end]) {
            end -= 1;
        }
        if start >= sibs.len() || start > end {
            return Vec::new();
        }
        expand_to_whole_line(text, self.range(sibs[start]).start..self.range(sibs[end]).end, true)
    }

    /// `CaseStatementsSelectioner`: the statements of the switch case at
    /// `e`, with and without its labels.
    fn case_statements(&self, e: El) -> Vec<Range<usize>> {
        let text = self.text;
        let mut out = Vec::new();
        if self.is_token(e, "{") || self.is_token(e, "}") {
            return out;
        }
        let Some(p) = self.parent(e) else { return out };
        if self.nodes[p].kind != K::CodeBlock || !self.parent(El::Node(p)).is_some_and(|s| self.nodes[s].kind == K::Switch) {
            return out;
        }
        let sibs = self.siblings_of(p);
        let Some(at) = sibs.iter().position(|s| *s == e) else { return out };
        let is_label = |s: El| self.kind(s) == Some(K::SwitchLabel);
        let mut case_start = at;
        let mut case_end = at;
        let mut label = is_label(e).then_some(at);
        if label.is_none() {
            let mut k = at;
            while k > 0 && !is_label(sibs[k - 1]) {
                k -= 1;
                if !self.is_ws(sibs[k]) {
                    case_start = k;
                }
            }
            label = k.checked_sub(1).filter(|&l| is_label(sibs[l]));
        }
        if let Some(mut l) = label {
            loop {
                let mut k = l;
                while k > 0 && self.is_ws(sibs[k - 1]) {
                    k -= 1;
                }
                if k > 0 && is_label(sibs[k - 1]) {
                    l = k - 1;
                } else {
                    break;
                }
            }
            label = Some(l);
        }
        let mut k = if self.is_ws(e) { at + 1 } else { at };
        while k < sibs.len() && is_label(sibs[k]) {
            k += 1;
            while k < sibs.len() && self.is_ws(sibs[k]) {
                k += 1;
            }
        }
        while k < sibs.len() && !is_label(sibs[k]) {
            if !self.is_ws(sibs[k]) && !self.kind(sibs[k]).is_some_and(is_java_token) {
                case_end = k;
            }
            k += 1;
        }
        let line_start = |o: usize| text[..o].rfind('\n').map_or(0, |i| i + 1);
        let end_of = self.range(sibs[case_end]).end;
        let end = (text[end_of..].find('\n').map_or(text.len(), |i| end_of + i) + 1).min(text.len());
        if !is_label(sibs[case_start]) {
            out.push(line_start(self.range(sibs[case_start]).start)..end);
        }
        if let Some(l) = label {
            out.push(line_start(self.range(sibs[l]).start)..end);
        }
        out
    }

    /// `LiteralSelectioner`: the word honoring escapes, the text inside the
    /// quotes.
    fn literal(&self, i: usize, caret: usize) -> Vec<Range<usize>> {
        let text = self.text;
        let r = self.nodes[i].range.clone();
        let mut out = base_select_range(text, r.clone());
        // The escape at the caret, or the word clipped to the text between
        // escapes.
        let escapes: Vec<Range<usize>> = {
            let mut v = Vec::new();
            let mut k = 0;
            let lexemes: Vec<usize> = self.lexemes.iter().copied().filter(|&o| o > r.start && o < r.end).collect();
            while k + 1 < lexemes.len() {
                if text.as_bytes()[lexemes[k]] == b'\\' {
                    v.push(lexemes[k]..lexemes[k + 1]);
                }
                k += 1;
            }
            v
        };
        if let Some(esc) = escapes.iter().find(|e| e.start <= caret && caret < e.end) {
            out.push(esc.clone());
        } else if let Some(w) = super::select_word::word_range(text, caret, is_ident) {
            let lo = escapes.iter().filter(|e| e.end <= caret).map(|e| e.end).max().unwrap_or(r.start);
            let hi = escapes.iter().filter(|e| e.start >= caret).map(|e| e.start).min().unwrap_or(r.end);
            let clipped = w.start.max(lo)..w.end.min(hi);
            if clipped.start < clipped.end {
                out.push(clipped);
            }
        }
        out.push(content_range(text, r));
        out
    }

    /// `DocCommentSelectioner`: from the first line with text to the end of
    /// the last.
    fn doc_content(&self, r: Range<usize>) -> Vec<Range<usize>> {
        let text = self.text;
        let body = &text[r.start + 3..r.end.saturating_sub(2).max(r.start + 3)];
        let start_in = body.find(|c: char| !matches!(c, ' ' | '*' | '\n' | '\t' | '\r'));
        let Some(start_in) = start_in else { return Vec::new() };
        let end_in = body.trim_end_matches([' ', '*', '\n', '\t', '\r']).len();
        let mut start = r.start + 3 + start_in;
        let b = text.as_bytes();
        while start > r.start + 3 && matches!(b[start - 1], b'*' | b' ' | b'\t') {
            start -= 1;
        }
        let line_start = text[..start].rfind('\n').map_or(0, |i| i + 1);
        let start = start.max(line_start);
        vec![start..r.start + 3 + end_in]
    }
}

/// `CodeBlockOrInitializerSelectioner.findOpeningBrace` / `findClosingBrace`:
/// from the first child after the last `{` to the last before the last `}`.
fn between_braces(psi: &Psi, sibs: &[El]) -> Option<Range<usize>> {
    let open = sibs.iter().rposition(|s| psi.is_token(*s, "{"))?;
    let mut j = open + 1;
    while j < sibs.len() && psi.is_ws(sibs[j]) {
        j += 1;
    }
    let start = psi.range(*sibs.get(j)?).start;
    let mut end = psi.range(*sibs.last()?).end;
    if let Some(close) = sibs.iter().rposition(|s| psi.is_token(*s, "}")) {
        let mut j = close.checked_sub(1)?;
        while j > 0 && psi.is_ws(sibs[j]) && psi.range(sibs[j]).start > start {
            j -= 1;
        }
        end = psi.range(sibs[j]).end;
    }
    Some(start..end)
}

/// `LiteralSelectioner.getContentRange`: inside the quotes; a text block's
/// lines.
fn content_range(text: &str, r: Range<usize>) -> Range<usize> {
    let b = text.as_bytes();
    let body = &text[r.clone()];
    if body.starts_with("\"\"\"") {
        let mut start = r.start + 3;
        while start < r.end && matches!(b[start], b' ' | b'\t' | b'\x0c') {
            start += 1;
        }
        if start < r.end && b[start] == b'\n' {
            start += 1;
        }
        let closed = body.len() >= 6 && body.ends_with("\"\"\"");
        let mut end = r.end as isize - if closed { 4 } else { 1 };
        while end >= start as isize {
            let c = b[end as usize];
            if c == b'\n' || !c.is_ascii_whitespace() {
                end += 1;
                break;
            }
            end -= 1;
        }
        let end = end.max(0) as usize;
        return if end < start { r } else { start..end };
    }
    let end = if body.len() > 1 && body.ends_with(['"', '\'']) { r.end - 1 } else { r.end };
    r.start + 1..end.max(r.start + 1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::index::select_word::parse_case;

    fn steps(marked: &str) -> Vec<String> {
        let (text, caret, mut sel) = parse_case(marked);
        let tree = crate::index::symbols::parse(crate::index::lang::Lang::Java, &text).unwrap();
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

    /// Runs IntelliJ's Java select word test directories (`before.java`
    /// with the caret, `after1.java`… with each step) under `JAVA_WS_DIR`.
    #[test]
    #[ignore]
    fn intellij_test_data() {
        let dir = std::path::PathBuf::from(std::env::var("JAVA_WS_DIR").unwrap());
        let mut names: Vec<_> = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
        names.sort();
        let (mut pass, mut fail) = (0, 0);
        for name in names {
            let read = |f: &str| std::fs::read_to_string(dir.join(&name).join(f)).ok();
            let (text, caret, mut sel) = parse_case(&read("before.java").unwrap());
            let tree = crate::index::symbols::parse(crate::index::lang::Lang::Java, &text).unwrap();
            let mut ok = true;
            for i in 1.. {
                let Some(expected) = read(&format!("after{i}.java")) else { break };
                let got = extend(&tree, &text, sel.clone(), caret).unwrap_or(sel.clone());
                // IntelliJ's checkResultByFile ignores trailing whitespace and the caret.
                let norm = |s: &str| s.replace("<caret>", "").lines().map(str::trim_end).collect::<Vec<_>>().join("\n").trim_end().to_string();
                let rendered = format!("{}<selection>{}</selection>{}", &text[..got.start], &text[got.clone()], &text[got.end..]);
                if norm(&rendered) != norm(&expected) {
                    println!("FAIL {name} step {i}: got {:?}", &text[got.clone()]);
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

    /// IntelliJ's own Java select word test data
    /// (java/java-tests/testData/codeInsight/selectWordAction).
    #[test]
    fn intellij_cases() {
        let cases: &[(&str, &[&str])] = &[
            // anonymousClass
            ("class C {\n    void m() {\n        new Runnable() {\n            <caret>public void run() {}\n        };\n    }\n}", &["public", "public void run() {}", "            public void run() {}\n", "{\n            public void run() {}\n        }", "Runnable() {\n            public void run() {}\n        }"]),
            // call1
            ("class C {\n    private void foo() {\n        <caret>a.b().c.d();\n    }\n}", &["a", "a.b", "a.b()", "a.b().c"]),
            // cast1
            ("class C {\n    private void foo() {\n        Test test = (Tes<caret>t)getTest();\n    }\n}", &["Test", "(Test)", "(Test)getTest()"]),
            // elseIf
            ("\npublic class TestClass {\n\n    public void test() {\n        if (true) {\n            System.out.println();\n        }\n        <caret>else if (true) {\n            System.out.println();\n        }\n        else {\n\n        }\n    }\n}", &["else", "        else if (true) {\n            System.out.println();\n        }\n"]),
            // forHeader
            ("class A {\n    void m(Object[] arr) {\n        for (Obje<caret>ct o : arr) {\n            System.out.println(o);\n        }\n    }\n}", &["Object", "Object o", "Object o : arr", "        for (Object o : arr) {\n            System.out.println(o);\n        }\n"]),
            // ifThenElse1
            ("package test;\n\npublic class TestClass {\n\n  public void test() {\n\t  if (true) {\n          System.out.println();\n\t  }\n      else {\n<selection><caret>         </selection>System.out.println();\n\t  }\n  }\n}", &["         System.out.println();\n", "{\n         System.out.println();\n\t  }", "      else {\n         System.out.println();\n\t  }\n", "\t  if (true) {\n          System.out.println();\n\t  }\n      else {\n         System.out.println();\n\t  }\n"]),
            // javaStartLine
            ("class C {\n<caret>    private void foo() {\n        if (a) {\n        }\n    }\n}", &["    ", "    private void foo() {\n        if (a) {\n        }\n    }\n"]),
            // lineComments
            ("package main;\n// comment1\n// comment2\n<caret>// comment3\n// comment4\nclass A {}", &["// comment3", "// comment3\n", "// comment1\n// comment2\n// comment3\n// comment4\n", "// comment1\n// comment2\n// comment3\n// comment4\nclass A {}", "package main;\n// comment1\n// comment2\n// comment3\n// comment4\nclass A {}"]),
            // literalEscape
            ("public class Test {\n  String s = \"\\nTe<caret>st\"\n}", &["Test", "\\nTest", "\"\\nTest\""]),
            // params1
            ("public class Test {\n  void foo() {\n      findTargetElement(\n        <caret>REFERENCED_ELEMENT_ACCEPTED\n        | SUPER_ACCEPTED,\n        offset\n      );\n  }\n}", &["REFERENCED_ELEMENT_ACCEPTED", "        REFERENCED_ELEMENT_ACCEPTED\n", "        REFERENCED_ELEMENT_ACCEPTED\n        | SUPER_ACCEPTED"]),
            // recordParams
            ("record Foo(int a, int<caret> b) {}", &["int", "int b", "int a, int b"]),
            // this
            ("package test;\n\npublic class TestClass {\n\n  public void test() {\n    if ( this.fo<caret>o ) {\n    }\n  }\n}", &["foo", "this.foo", "    if ( this.foo ) {\n    }\n"]),
            // tryCatchFinally
            ("class Foo {\n  public void foo() {\n    try {\n\n    } catch(Exception e) {\n\n    } fin<caret>ally {\n\n    }\n  }\n}", &["finally", "finally {\n\n    }", "    try {\n\n    } catch(Exception e) {\n\n    } finally {\n\n    }\n"]),
            // twoComments
            ("class C {\n    /**\n     * doc\n     */\n    // line\n    void <caret>m() {}\n}", &["m", "void m() {}", "// line\n    void m() {}", "    // line\n    void m() {}\n", "    /**\n     * doc\n     */\n    // line\n    void m() {}\n"]),
            // unclosedLiteral
            ("class Test {{\n  String s = \"one <caret>two three\n}}", &["two", "one two three", "\"one two three"]),
            // wordWithApostrophe
            ("// do<caret>n't\nclass C {}", &["don", "don't", "// don't"]),
        ];
        for (marked, want) in cases {
            let got = steps(marked);
            assert_eq!(&got[..want.len().min(got.len())], *want, "{marked}");
        }
    }

    #[test]
    fn grows_like_intellij() {
        assert_eq!(steps("class C {\n    void f() {\n        <caret>System.out.println(\"\");\n    }\n}\n")[..4], ["System", "System.out", "System.out.println", "System.out.println(\"\")"]);
    }
}
