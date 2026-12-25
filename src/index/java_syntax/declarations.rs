//! `FileParser` and `DeclarationParser`: a file, its classes, their members
//! and the parameters of methods and lambdas.

use super::Parser;
use super::expressions::Expr;
use super::lexer::T;
use super::names::{ANNOTATION, Declared, FUNCTION};
use super::references::{DISJUNCTIONS, EAT_LAST_DOT, ELLIPSIS, Reference, TypeInfo, VAR_TYPE, WILDCARD};

/// Where a declaration is.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Context {
    File,
    Class,
    CodeBlock,
    AnnotationInterface,
}

/// What a list in parentheses has.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum List {
    Method,
    Resource,
    /// With the parameters' types.
    TypedLambda,
    Lambda,
    Record,
}

/// What an element of such a list was read as.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Element {
    Whole,
    Unfinished,
}

fn starts_type(kind: T) -> bool {
    kind.is_primitive() || matches!(kind, T::Ident | T::At | T::Var)
}

impl Parser<'_> {
    pub(super) fn file(&mut self) {
        self.package();
        self.imports();
        let mut invalid = None;
        while let Some(kind) = self.next() {
            if kind == T::Semicolon {
                self.advance();
                continue;
            }
            // `module a.b { … }`, `open module`.
            if self.is_word("module") && self.ahead(1) == Some(T::Ident) || self.is_word("open") && self.ahead(1) == Some(T::Ident) {
                return self.give_up();
            }
            let start = self.at;
            if self.declaration(Context::File) {
                if let Some(from) = invalid.take() {
                    self.wrong(from..start, "'class' or 'interface' expected");
                }
                continue;
            }
            invalid.get_or_insert(self.at);
            self.advance();
        }
        if let Some(from) = invalid {
            self.wrong(from..self.at, "'class' or 'interface' expected");
        }
    }

    fn package(&mut self) {
        let start = self.mark();
        if !self.eat(T::Package) {
            self.annotations();
            if !self.eat(T::Package) {
                self.back_to(start);
                return;
            }
        }
        if self.reference(Reference { eat_last_dot: true, ..Reference::default() }) {
            self.semicolon();
        } else {
            self.wrong(start.at..self.at, "'class' or 'interface' expected");
        }
    }

    fn imports(&mut self) {
        // What isn't an import before one.
        let mut invalid: Option<super::Mark> = None;
        while let Some(kind) = self.next() {
            let word = kind == T::Ident && matches!(self.word(), "open" | "module" | "sealed");
            if kind.is_modifier() || kind.is_class() || kind == T::At || word || self.is_record() {
                break;
            }
            if kind == T::Semicolon {
                self.advance();
                continue;
            }
            if kind == T::Import {
                if let Some(from) = invalid.take() {
                    self.wrong(from.at..self.at, "Unexpected token");
                }
                self.import();
                continue;
            }
            invalid.get_or_insert(self.mark());
            self.advance();
        }
        if let Some(from) = invalid {
            self.back_to(from);
        }
    }

    fn import(&mut self) {
        self.advance();
        let module = self.is_word("module");
        if module && self.ahead(1) == Some(T::Ident) {
            self.advance();
            // A module's name.
            self.advance();
            while self.eat(T::Dot) {
                if !self.eat(T::Ident) {
                    self.missing("Identifier expected");
                }
            }
            self.semicolon();
            return;
        }
        let is_static = self.eat(T::Static);
        let mut info = TypeInfo::default();
        self.reference_of(Reference { eat_last_dot: true, import: true, ..Reference::default() }, &mut info);
        self.imports_name(is_static);
        if info.errors {
            return;
        }
        if module && !is_static && !self.is(T::Semicolon) {
            self.missing("Identifier or ';' expected");
        } else {
            self.semicolon();
        }
    }

    /// `{ … }` of a class.
    fn class_body(&mut self, annotation: bool, is_enum: bool) {
        if !self.deeper() {
            return;
        }
        let (body, closed) = self.balanced(self.at);
        let outer = std::mem::replace(&mut self.stop, if closed { body.end - 1 } else { body.end });
        let outer_scope = (self.scope_end, std::mem::replace(&mut self.class_body, body.clone()));
        self.scope_end = body.end;
        self.advance();
        if is_enum {
            self.enum_constants();
        }
        self.members(if annotation { Context::AnnotationInterface } else { Context::Class });
        self.stop = outer;
        (self.scope_end, self.class_body) = outer_scope;
        self.expect(T::RBrace, "'}' expected");
        self.depth -= 1;
    }

    /// The body of `new Name() { … }` or of an enum constant.
    pub(super) fn anonymous_body(&mut self) {
        let outer = std::mem::replace(&mut self.in_interface, false);
        self.class_body(false, false);
        self.in_interface = outer;
    }

    /// Whether it is a class, `modifiers` past its modifiers.
    fn class(&mut self, annotation: bool, context: Context) {
        let start = self.mark();
        self.class_at(annotation, context, start);
        self.end_scope(start);
        self.class_region(start.at);
    }

    fn class_at(&mut self, annotation: bool, context: Context, start: super::Mark) {
        let interface = self.is(T::Interface);
        let mut is_enum = false;
        if self.is_record() {
            self.keyword(1);
            if self.ahead(1) != Some(T::Ident) {
                self.advance();
                self.missing("Identifier expected");
                return;
            }
            if context == Context::CodeBlock && !matches!(self.ahead(2), Some(T::LParen | T::Lt)) {
                self.advance_by(2);
                self.missing("'<' or '(' expected");
                return;
            }
        } else {
            is_enum = self.is(T::Enum);
        }
        self.advance();
        if !self.expect(T::Ident, "Identifier expected") {
            return;
        }
        self.declares(self.at - 1, Declared::Class, true);
        let name = self.at - 1;
        self.type_parameters();
        if self.is(T::LParen) {
            self.element_list(List::Record);
        }
        self.reference_list(T::Extends, T::Comma);
        self.reference_list(T::Implements, T::Comma);
        if self.is_word("permits") {
            // As a list of its own: the word is its keyword here.
            self.keyword(1);
            self.reference_list(T::Ident, T::Comma);
        }
        if !self.is(T::LBrace) {
            let start = self.at;
            while self.eat_any(&[T::Ident, T::Comma, T::Extends, T::Implements, T::LParen]) {}
            self.wrong(start..self.at, "'{' expected");
        }
        if self.is(T::LBrace) {
            self.record_components_in(start, self.balanced(self.at).0);
            let outer = std::mem::replace(&mut self.in_interface, interface);
            let body = self.at;
            self.class_body(annotation, is_enum);
            self.class_known(name..body, body, true);
            self.in_interface = outer;
        }
    }

    fn enum_constants(&mut self) {
        let mut first = true;
        while self.next().is_some() {
            if self.eat(T::Semicolon) {
                return;
            }
            if self.is_any(&[T::Private, T::Protected]) {
                self.missing("';' expected");
                return;
            }
            if !self.enum_constant() && self.is(T::Comma) && first && !matches!(self.ahead(1), Some(T::Semicolon | T::RBrace)) {
                self.missing("Identifier expected");
            }
            first = false;
            let mut commas = 0;
            while self.is(T::Comma) {
                if commas > 0 {
                    self.missing("Identifier expected");
                }
                self.advance();
                commas += 1;
            }
            if commas == 0 && self.next().is_some_and(|k| k != T::Semicolon) {
                self.missing("',' or ';' expected");
                return;
            }
        }
    }

    fn enum_constant(&mut self) -> bool {
        let start = self.mark();
        self.modifiers();
        if !self.eat(T::Ident) {
            self.back_to(start);
            return false;
        }
        self.declares(self.at - 1, Declared::Field { is_static: true }, true);
        let (name, arguments) = (self.at - 1, self.at);
        if self.is(T::LParen) {
            self.argument_list();
        }
        let arguments = arguments..self.at;
        if self.is(T::LBrace) {
            self.anonymous_body();
            self.anonymous_region(name, arguments);
        }
        true
    }

    fn members(&mut self, context: Context) {
        let mut invalid = None;
        while let Some(kind) = self.next().filter(|k| *k != T::RBrace) {
            if kind == T::Semicolon {
                if let Some(from) = invalid.take() {
                    self.wrong(from..self.at, "Unexpected token");
                }
                self.advance();
                continue;
            }
            let start = self.at;
            if self.declaration(context) {
                if let Some(from) = invalid.take() {
                    self.wrong(from..start, "Unexpected token");
                }
                continue;
            }
            invalid.get_or_insert(self.at);
            if !self.reference(Reference { eat_last_dot: true, parameters: true, ..Reference::default() }) {
                self.advance();
            }
        }
        if let Some(from) = invalid {
            self.wrong(from..self.at, "Unexpected token");
        }
    }

    /// Whether a declaration is there, whole or not.
    pub(super) fn declaration(&mut self, context: Context) -> bool {
        let Some(kind) = self.next() else { return false };
        if kind == T::LBrace {
            if matches!(context, Context::File | Context::CodeBlock) {
                return false;
            }
        } else if !self.is_record() && !self.is_word("sealed") && !self.is_non_sealed() && !starts_type(kind) && !kind.is_modifier() && !kind.is_class() && (context == Context::CodeBlock || kind != T::Lt) {
            return false;
        }
        let start = self.mark();
        self.modifiers();
        let modified = self.at > start.at;
        if self.eat(T::At) {
            if self.is(T::Interface) {
                self.class(true, context);
                return true;
            }
            self.back_to(start);
            return false;
        }
        if self.next().is_some_and(T::is_class) || self.is_record() {
            self.class(false, context);
            return true;
        }
        let type_parameters = (self.is(T::Lt) && context != Context::CodeBlock).then(|| {
            let from = self.at;
            self.type_parameters();
            from..self.at
        });
        if self.is(T::LBrace) {
            if context == Context::CodeBlock {
                self.missing("Identifier or type expected");
                return true;
            }
            if let Some(list) = type_parameters {
                self.wrong(list, "Unexpected token");
            }
            self.code_block();
            return true;
        }
        let mut found: Option<TypeInfo> = None;
        if self.next().is_some_and(starts_type) {
            let before = self.mark();
            let flags = EAT_LAST_DOT | WILDCARD | if context == Context::CodeBlock { VAR_TYPE } else { 0 };
            found = self.type_info(flags);
            if found.is_none() {
                self.back_to(before);
            } else if self.is_any(&[T::LParen, T::LBrace, T::Throws]) {
                // A constructor.
                if context == Context::CodeBlock {
                    self.back_to(start);
                    return false;
                }
                self.back_to(before);
                self.annotations();
                if !self.eat(T::Ident) {
                    self.wrong(self.at..self.at + 1, "Identifier expected");
                    self.advance();
                }
                if self.is_any(&[T::LParen, T::LBrace, T::Throws]) && self.tokens[self.at - 1].kind == T::Ident {
                    self.style_from(self.at - 1, FUNCTION);
                }
                match self.next() {
                    Some(T::LParen) => {
                        self.method(false, true);
                        self.end_scope(start);
                    }
                    Some(T::LBrace) => self.method_body(),
                    Some(T::Throws) => {
                        self.reference_list(T::Throws, T::Comma);
                        self.method_body();
                    }
                    _ => {
                        self.back_to(start);
                        return false;
                    }
                }
                return true;
            }
        }
        let Some(found) = found else {
            self.wrong(type_parameters.unwrap_or(self.at..self.at), "Identifier or type expected");
            return true;
        };
        if !self.eat(T::Ident) {
            if context == Context::CodeBlock && !modified && !(found.primitive && !self.is(T::Dot)) {
                self.back_to(start);
                return false;
            }
            if let Some(list) = type_parameters {
                self.wrong(list, "Unexpected token");
            }
            self.missing("Identifier expected");
            return true;
        }
        if self.is(T::LParen) && context != Context::CodeBlock {
            self.declares(self.at - 1, Declared::Method { is_static: self.has_modifier(start, T::Static) }, true);
            if self.has_modifier(start, T::Private) {
                self.declared_private();
            }
            self.method(context == Context::AnnotationInterface, false);
            self.end_scope(start);
            return true;
        }
        if let Some(list) = type_parameters {
            self.wrong(list, "Unexpected token");
        }
        self.variables(start, context)
    }

    /// Whether it is among the tokens since `start`, up to a name.
    fn has_modifier(&self, start: super::Mark, modifier: T) -> bool {
        self.tokens[start.at..self.at].iter().any(|t| t.kind == modifier)
    }

    /// `record` where a record starts, whole or not.
    pub(super) fn is_record(&self) -> bool {
        self.is_word("record") && self.ahead(1).is_some_and(|k| k.is_modifier() || k.is_class() || starts_type(k) || matches!(k, T::LBrace | T::RBrace))
    }

    /// `non-sealed`, three tokens.
    pub(super) fn is_non_sealed(&self) -> bool {
        self.is_word("non") && self.ahead(1) == Some(T::Minus) && self.tokens.get(self.at + 2).is_some_and(|t| &self.text[t.start..t.end] == "sealed")
    }

    pub(super) fn modifiers(&mut self) {
        while let Some(kind) = self.next() {
            if self.is_non_sealed() {
                self.keyword(3);
                self.advance_by(3);
            } else if self.is_word("sealed") {
                self.keyword(1);
                self.advance();
            } else if kind.is_modifier() {
                self.advance();
            } else if kind == T::At && !self.ahead(1).is_some_and(T::is_keyword) {
                self.annotation();
            } else {
                break;
            }
        }
    }

    /// A method from its `(` on.
    fn method(&mut self, annotation: bool, constructor: bool) {
        self.element_list(List::Method);
        self.brackets(constructor.then_some("'{' expected"));
        self.reference_list(T::Throws, T::Comma);
        if annotation && self.eat(T::Default) && !self.annotation_value() {
            self.missing("Value expected");
        }
        self.method_body();
    }

    fn method_body(&mut self) {
        if !self.is_any(&[T::Semicolon, T::LBrace]) {
            let start = self.at;
            // A signature is over with its line.
            while !self.starts_line() && self.eat_any(&[T::Ident, T::Comma, T::Throws]) {}
            self.wrong(start..self.at, "'{' or ';' expected");
        }
        if !self.eat(T::Semicolon) && self.is(T::LBrace) {
            self.code_block();
        }
    }

    /// Whether the next token is the first on its line.
    fn starts_line(&self) -> bool {
        let at = self.tokens.get(self.at).map_or(self.text.len(), |t| t.start);
        self.text[..at].trim_end_matches([' ', '\t']).ends_with('\n')
    }

    pub(super) fn element_list(&mut self, list: List) {
        let lambda = matches!(list, List::TypedLambda | List::Lambda);
        let resources = list == List::Resource;
        let open = self.eat(T::LParen);
        let delimiter = if resources { T::Semicolon } else { T::Comma };
        let no_delimiter = if resources { "';' expected" } else { "',' expected" };
        let no_element = if resources { "Resource definition expected" } else { "Parameter expected" };
        // What doesn't belong there: from where, and what is instead of it.
        let mut invalid: Option<(usize, &'static str)> = None;
        let (mut delimiter_next, mut empty) = (false, true);
        loop {
            let next = self.next();
            let stops = next.is_none_or(|k| matches!(k, T::RParen | T::LBrace | T::Arrow) || k == T::Semicolon && list == List::Method);
            if stops {
                let no_last = !delimiter_next && empty == resources;
                if no_last {
                    self.missing(if lambda { "Parameter expected" } else { "Identifier or type expected" });
                }
                if next == Some(T::RParen) {
                    self.close_invalid(&mut invalid, self.at);
                    self.advance();
                } else if !no_last || resources {
                    self.close_invalid(&mut invalid, self.at);
                    if open {
                        self.missing("')' expected");
                    }
                }
                break;
            }
            if delimiter_next {
                if self.is(delimiter) {
                    delimiter_next = false;
                    self.close_invalid(&mut invalid, self.at);
                    self.advance();
                    continue;
                }
            } else {
                let start = self.at;
                let element = match list {
                    List::Record => self.record_component(),
                    List::Method => self.parameter(ELLIPSIS),
                    List::Resource => self.resource(),
                    List::TypedLambda | List::Lambda => self.list_element(list == List::TypedLambda, ELLIPSIS | VAR_TYPE, false),
                };
                if element.is_some() {
                    delimiter_next = true;
                    self.close_invalid(&mut invalid, start);
                    empty = false;
                    continue;
                }
            }
            if invalid.is_none() {
                if self.is(delimiter) {
                    self.missing(no_element);
                    self.advance();
                    if empty && resources {
                        empty = false;
                    }
                    continue;
                }
                invalid = Some((self.at, if delimiter_next { no_delimiter } else { no_element }));
            }
            if !self.reference(Reference { eat_last_dot: true, parameters: true, ..Reference::default() }) && self.next().is_some() {
                self.advance();
            }
        }
        self.close_invalid(&mut invalid, self.at);
    }

    fn close_invalid(&mut self, invalid: &mut Option<(usize, &'static str)>, end: usize) {
        if let Some((from, message)) = invalid.take() {
            self.wrong(from..end, message);
        }
    }

    pub(super) fn parameter(&mut self, flags: u8) -> Option<Element> {
        self.list_element(true, flags, false)
    }

    fn record_component(&mut self) -> Option<Element> {
        self.list_element_of(true, ELLIPSIS, false, Declared::Field { is_static: false })
    }

    /// The parameter of a `catch`.
    pub(super) fn catch_parameter(&mut self) -> bool {
        self.parameter(DISJUNCTIONS).is_some()
    }

    fn resource(&mut self) -> Option<Element> {
        let start = self.mark();
        let expr = self.expression();
        if matches!(expr, Some(Expr::Reference | Expr::This | Expr::Call | Expr::New)) && !self.is(T::Ident) {
            return Some(Element::Whole);
        }
        self.back_to(start);
        self.list_element_of(true, VAR_TYPE, true, Declared::Local { assigned: true })
    }

    fn list_element(&mut self, typed: bool, flags: u8, resource: bool) -> Option<Element> {
        self.list_element_of(typed, flags, resource, Declared::Parameter)
    }

    fn list_element_of(&mut self, typed: bool, flags: u8, resource: bool, what: Declared) -> Option<Element> {
        let start = self.mark();
        if typed {
            self.modifiers();
            let modified = self.at > start.at;
            if self.type_info(EAT_LAST_DOT | WILDCARD | flags).is_none() {
                if !modified {
                    self.back_to(start);
                    return None;
                }
                self.missing("Type expected");
                self.greedy = Some(self.at);
            }
            if self.is(T::This) || self.is(T::Ident) && self.ahead(1) == Some(T::Dot) {
                // `Outer Outer.this`.
                let receiver = self.mark();
                if self.expression() == Some(Expr::This) {
                    return Some(Element::Unfinished);
                }
                self.back_to(receiver);
            }
        } else {
            self.greedy = Some(self.at);
        }
        if !self.expect(T::Ident, "Identifier expected") {
            return Some(Element::Unfinished);
        }
        self.declares(self.at - 1, what, self.has_modifier(start, T::Final));
        if !resource {
            self.brackets(None);
        } else if self.expect(T::Eq, "'=' expected") && self.expression().is_none() {
            self.missing("Expression expected");
        }
        Some(Element::Whole)
    }

    /// Fields or local variables, past the first one's name.
    fn variables(&mut self, start: super::Mark, context: Context) -> bool {
        let (mut unclosed, mut eats_semicolon) = (false, true);
        let is_static = self.in_interface || context == Context::AnnotationInterface || self.has_modifier(start, T::Static);
        let fixed = self.has_modifier(start, T::Final);
        let (mut assigned, mut bare);
        loop {
            assigned = false;
            let is_assigned = self.is(T::Eq);
            let what = if context == Context::CodeBlock { Declared::Local { assigned: is_assigned } } else { Declared::Field { is_static } };
            self.declares(self.at - 1, what, fixed);
            if self.has_modifier(start, T::Private) {
                self.declared_private();
            }
            let name = self.at;
            if !self.brackets(None) {
                unclosed = true;
            }
            bare = self.at == name && !is_assigned;
            if self.eat(T::Eq) {
                if self.expression().is_none() {
                    self.missing("Expression expected");
                    self.declared_unassigned();
                    unclosed = true;
                    break;
                }
                assigned = true;
            }
            if !self.eat(T::Comma) {
                break;
            }
            if !self.eat(T::Ident) {
                self.missing("Identifier expected");
                (unclosed, eats_semicolon) = (true, false);
                break;
            }
        }
        if eats_semicolon && self.eat(T::Semicolon) {
            return true;
        }
        // `int x` on a line and `foo(…)` on the next: the variable is the
        // first line's.
        if self.next().is_some() && !assigned {
            let line = self.text[..self.tokens[self.at].start].rfind(['\n', '\r']);
            let after_line = line.map(|line| self.tokens.partition_point(|t| t.start < line));
            if let Some(first) = after_line.filter(|first| *first > start.at && *first < self.at) {
                self.back_to(start);
                let outer = std::mem::replace(&mut self.stop, first);
                let found = self.declaration(context);
                self.stop = outer;
                return found;
            }
        }
        if !unclosed {
            self.missing("';' expected");
            if bare {
                self.declared_unfinished();
            }
        }
        true
    }

    /// `[]` after a name; false when one isn't closed.
    fn brackets(&mut self, unexpected: Option<&'static str>) -> bool {
        if !self.is_any(&[T::LBracket, T::At]) {
            return true;
        }
        let start = self.mark();
        let mut count = 0;
        loop {
            self.annotations();
            if !self.eat(T::LBracket) {
                break;
            }
            count += 1;
            if !self.eat(T::RBracket) {
                break;
            }
            count += 1;
        }
        if count == 0 {
            // The next declaration's annotation.
            self.back_to(start);
            return true;
        }
        if let Some(message) = unexpected {
            self.wrong(start.at..self.at, message);
        }
        if count % 2 != 0 {
            self.missing("']' expected");
            return false;
        }
        true
    }

    /// Whether there are any.
    pub(super) fn annotations(&mut self) -> bool {
        let found = self.is(T::At);
        while self.is(T::At) {
            self.annotation();
        }
        found
    }

    fn annotation(&mut self) {
        let start = self.at;
        self.advance();
        if !self.is(T::Ident) || !self.reference(Reference { eat_last_dot: true, ..Reference::default() }) {
            self.missing("Class reference expected");
        } else {
            // `@a.` ends before its `.`.
            let end = self.at;
            if self.tokens[end - 1].kind == T::Dot {
                self.at -= 1;
            }
            self.style_from(start, ANNOTATION);
            self.at = end;
        }
        if !self.eat(T::LParen) || self.eat(T::RParen) {
            return;
        }
        const NONE: &str = "Annotation attribute or ')' expected";
        const MORE: &str = "',' or ')' expected";
        if self.next().is_none() {
            self.missing(NONE);
            return;
        }
        let mut found = self.annotation_element();
        loop {
            match self.next() {
                None => {
                    self.missing(if found { MORE } else { NONE });
                    return;
                }
                Some(T::RParen) => {
                    self.advance();
                    return;
                }
                Some(T::Comma) => {
                    self.advance();
                    found = self.annotation_element();
                    if !found {
                        self.missing("Annotation attribute of the form 'name=value' expected");
                        if !self.is_any(&[T::Comma, T::RParen]) {
                            return;
                        }
                    }
                }
                Some(_) => {
                    self.missing(if found { MORE } else { NONE });
                    if !matches!(self.ahead(1), Some(T::Comma | T::RParen)) {
                        return;
                    }
                    self.advance();
                }
            }
        }
    }

    fn annotation_element(&mut self) -> bool {
        let start = self.mark();
        let value = self.annotation_value();
        if !self.is(T::Eq) {
            return value;
        }
        self.back_to(start);
        self.greedy = Some(self.at);
        self.expect(T::Ident, "Identifier expected");
        self.eat(T::Eq);
        if !self.annotation_value() {
            self.missing("Value expected");
        }
        true
    }

    fn annotation_value(&mut self) -> bool {
        match self.next() {
            Some(T::At) => {
                self.annotation();
                true
            }
            Some(T::LBrace) => {
                self.array_initializer(true);
                true
            }
            _ => self.conditional().is_some(),
        }
    }

    pub(super) fn array_element(&mut self, annotation: bool) -> bool {
        if annotation { self.annotation_value() } else { self.expression().is_some() }
    }
}
