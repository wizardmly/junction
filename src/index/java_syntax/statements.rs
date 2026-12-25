//! `StatementParser` and `PatternParser`: blocks of code.

use super::{Block, Parser};
use super::declarations::{Context, Element, List};
use super::expressions::Expr;
use super::lexer::T;
use super::names::Declared;
use super::references::{EAT_LAST_DOT, VAR_TYPE, WILDCARD};

impl Parser<'_> {
    /// `{ … }`, to be parsed later. Whether it is there.
    pub(super) fn code_block(&mut self) -> bool {
        if !self.is(T::LBrace) {
            return false;
        }
        let (block, closed) = self.balanced(self.at);
        self.at = block.end;
        self.blocks.push(Block { tokens: block, class_body: self.class_body.clone() });
        if !closed {
            self.greedy = Some(self.at);
        }
        true
    }

    /// The block's statements. `whole`: nothing comes after its `}`.
    pub(super) fn code_block_deep(&mut self, whole: bool) {
        self.advance();
        while let Some(kind) = self.next() {
            let before = self.at;
            if self.statement() {
                // Nothing the next round would do differently.
                if self.at == before {
                    break;
                }
                continue;
            }
            if self.is(T::RBrace) && (!whole || self.at + 1 >= self.stop) {
                break;
            }
            let message = match kind {
                T::Else => "'else' without 'if'",
                T::Catch => "'catch' without 'try'",
                T::Finally => "'finally' without 'try'",
                _ => "Unexpected token",
            };
            self.wrong(self.at..self.at + 1, message);
            self.advance();
        }
        self.expect(T::RBrace, "'}' expected");
    }

    /// Whether a statement is there, whole or not.
    fn statement(&mut self) -> bool {
        if !self.deeper() {
            return false;
        }
        let found = self.statement_at();
        self.depth -= 1;
        found
    }

    fn statement_at(&mut self) -> bool {
        let Some(kind) = self.next() else { return false };
        match kind {
            T::If => self.if_statement(),
            T::While => self.with_condition(false),
            T::For => {
                let start = self.mark();
                self.for_statement();
                self.end_scope(start);
            }
            T::Do => self.do_while(),
            T::Switch | T::Synchronized => self.with_condition(true),
            T::Case | T::Default => self.switch_label(),
            T::Break | T::Continue => {
                self.advance();
                self.eat(T::Ident);
                self.semicolon();
            }
            T::Ident if self.is_yield() => {
                self.keyword(1);
                self.then_expression();
            }
            T::Return => {
                self.advance();
                self.expression();
                self.semicolon();
            }
            T::Throw => self.then_expression(),
            T::Try => self.try_statement(),
            T::Assert => self.assert_statement(),
            T::LBrace => {
                self.code_block();
            }
            T::Semicolon => self.advance(),
            _ => return self.expression_or_declaration(kind),
        }
        true
    }

    /// `throw x;`, `yield x;`.
    fn then_expression(&mut self) {
        self.advance();
        if self.expression().is_none() {
            self.missing("Expression expected");
        } else {
            self.semicolon();
        }
    }

    fn expression_or_declaration(&mut self, kind: T) -> bool {
        if matches!(kind, T::Ident | T::At) {
            let start = self.mark();
            let non_sealed = self.is_non_sealed();
            self.annotations();
            if self.eat(T::Ident) {
                while self.is(T::Dot) && self.ahead(1) == Some(T::Ident) {
                    self.advance_by(2);
                }
            }
            let (generic, annotated) = (self.is(T::Lt), self.is(T::Dot) && self.ahead(1) == Some(T::At));
            self.back_to(start);
            if generic || annotated || non_sealed {
                if self.declaration(Context::CodeBlock) {
                    return true;
                }
                let found = self.type_info(0);
                let not_generic = generic && !found.as_ref().is_some_and(|t| t.parameterized);
                if !not_generic && (found.is_none() || !self.is(T::DoubleColon)) {
                    self.missing("Identifier expected");
                    if found.is_none() {
                        self.advance();
                    }
                    return true;
                }
                // `List<String>::new` is an expression.
                self.back_to(start);
            }
        }

        let start = self.mark();
        let expr = self.expression();
        let mut declares = None;
        if let Some(expr) = expr {
            let end = self.at;
            let mut several = false;
            while self.is(T::Comma) {
                let comma = self.mark();
                self.advance();
                if self.expression().is_none() {
                    self.back_to(comma);
                    break;
                }
                several = true;
            }
            if several || expr != Expr::Reference {
                self.semicolon();
                return true;
            }
            self.back_to(start);
            if end == start.at + 1 && self.is_word("record") {
                declares = Some(T::Ident);
            } else if end == start.at + 1 && self.is_word("var") {
                declares = Some(T::Var);
            }
        }
        if self.declaration(Context::CodeBlock) {
            return true;
        }
        if self.is(T::Ident) && self.ahead(1) == Some(T::Colon) {
            self.advance_by(2);
            self.statement();
            return true;
        }
        if expr.is_none() {
            return false;
        }
        if let Some(kind) = declares {
            self.remap(kind);
            self.advance();
            self.missing("Identifier expected");
        } else {
            self.expression();
            self.semicolon();
        }
        true
    }

    fn is_yield(&self) -> bool {
        use T::*;
        if !self.is_word("yield") {
            return false;
        }
        match self.ahead(1).filter(|_| self.at + 1 < self.stop) {
            None => true,
            Some(PlusPlus | MinusMinus) => self.ahead(2) != Some(Semicolon),
            Some(kind) => kind.is_literal() || matches!(kind, Plus | Minus | Not | Tilde | Super | This | Ident | Switch | New | LParen | RBrace | Semicolon | Case),
        }
    }

    fn if_statement(&mut self) {
        // `else if` after `else if`, without going deeper.
        loop {
            self.advance();
            if !self.condition() {
                return;
            }
            if !self.statement() {
                self.missing("Statement expected");
                return;
            }
            if !self.eat(T::Else) {
                return;
            }
            if self.is(T::If) {
                continue;
            }
            if !self.statement() {
                self.missing("Statement expected");
            }
            return;
        }
    }

    /// `while (…) x;`, `switch (…) { … }`.
    pub(super) fn with_condition(&mut self, block: bool) {
        self.advance();
        if self.condition() {
            let body = if block { self.code_block() } else { self.statement() };
            if !body {
                self.missing(if block { "'{' expected" } else { "Statement expected" });
            }
        }
    }

    /// `(…)`; whether it is closed.
    fn condition(&mut self) -> bool {
        if !self.expect(T::LParen, "'(' expected") {
            return false;
        }
        let start = self.mark();
        if self.expression().is_none() || self.is(T::Semicolon) {
            self.back_to(start);
            self.missing("Expression expected");
            return self.eat(T::RParen);
        }
        self.expect(T::RParen, "')' expected")
    }

    fn for_statement(&mut self) {
        self.advance();
        if !self.expect(T::LParen, "'(' expected") {
            return;
        }
        if self.is_record_pattern_in_for() {
            self.pattern(false);
            if self.is(T::Colon) {
                return self.for_each();
            }
            self.missing("':' expected");
            while self.next().is_some_and(|k| k != T::RParen) {
                self.advance();
            }
            if self.next().is_some() {
                self.for_each_body();
            }
            return;
        }
        let start = self.mark();
        if self.parameter(VAR_TYPE) == Some(Element::Whole) && self.is(T::Colon) {
            return self.for_each();
        }
        self.back_to(start);
        self.for_loop();
    }

    /// `for (Point(int x, int y) : points)`, not `for (init(a, b);;)`.
    fn is_record_pattern_in_for(&mut self) -> bool {
        let start = self.mark();
        let mut found = self.starts_pattern() && self.is(T::LParen);
        if found {
            let mut depth = 0usize;
            loop {
                match self.next() {
                    None => {
                        found = false;
                        break;
                    }
                    Some(T::LParen) => depth += 1,
                    Some(T::RParen) => depth -= 1,
                    _ => {}
                }
                self.advance();
                if depth == 0 {
                    found = !self.is_any(&[T::Semicolon, T::Dot, T::Comma]);
                    break;
                }
            }
        }
        self.back_to(start);
        found
    }

    fn for_loop(&mut self) {
        if !self.statement() {
            self.missing("Statement expected");
            if !self.eat(T::RParen) {
                return;
            }
        } else {
            let mut told = false;
            if self.tokens[self.at - 1].kind != T::Semicolon {
                told = !self.expect(T::Semicolon, "';' expected");
            }
            told &= self.expression().is_none();
            if !self.eat(T::Semicolon) {
                if !told {
                    self.missing("';' expected");
                }
                if !self.eat(T::RParen) {
                    return;
                }
            } else {
                if self.expression().is_some() {
                    while self.eat(T::Comma) {
                        if self.expression().is_none() {
                            self.missing("Expression expected");
                        }
                    }
                }
                if !self.expect(T::RParen, "')' expected") {
                    return;
                }
            }
        }
        if !self.statement() {
            self.missing("Statement expected");
        }
    }

    /// From the `:` on.
    fn for_each(&mut self) {
        self.advance();
        if self.expression().is_none() {
            self.missing("Expression expected");
        }
        self.for_each_body();
    }

    fn for_each_body(&mut self) {
        if self.expect(T::RParen, "')' expected") && !self.statement() {
            self.missing("Statement expected");
        }
    }

    fn do_while(&mut self) {
        self.advance();
        if !self.statement() {
            self.missing("Statement expected");
        } else if self.expect(T::While, "'while' expected") && self.condition() {
            self.semicolon();
        }
    }

    fn switch_label(&mut self) {
        let case = self.is(T::Case);
        self.advance();
        if case {
            self.greedy = Some(self.at);
            loop {
                let start = self.at;
                if self.case_label() {
                    self.uses_case(start);
                } else {
                    self.missing("Expression, pattern, 'default' or 'null' expected");
                }
                if !self.eat(T::Comma) {
                    break;
                }
            }
            if self.is_word("when") {
                self.remap(T::When);
                self.advance();
                if self.expression_without_lambda().is_none() {
                    self.missing("Expression expected");
                }
            }
        }
        if !self.eat(T::Arrow) {
            self.expect(T::Colon, "':' or '->' expected");
            return;
        }
        if self.code_block() {
            let start = self.at;
            while self.eat(T::Semicolon) {}
            if self.at > start {
                self.wrong(start..self.at, "'case', 'default' or '}' expected");
            }
        } else if self.is(T::Throw) {
            self.then_expression();
        } else if self.expression().is_some() {
            self.semicolon();
        } else {
            self.missing("Expression, block or throw statement expected");
            self.eat(T::Semicolon);
        }
    }

    fn case_label(&mut self) -> bool {
        if self.eat(T::Default) {
            return true;
        }
        if self.is_pattern() {
            self.pattern(false);
            return true;
        }
        self.expression_without_lambda().is_some()
    }

    fn try_statement(&mut self) {
        let start = self.mark();
        self.advance();
        let resources = self.is(T::LParen);
        if resources {
            self.element_list(List::Resource);
        }
        let body = self.code_block();
        self.end_scope(start);
        if !body {
            self.missing("'{' expected");
            return;
        }
        if !resources && !self.is_any(&[T::Catch, T::Finally]) {
            self.missing("'catch' or 'finally' expected");
            return;
        }
        while self.is(T::Catch) {
            if !self.catch() {
                break;
            }
        }
        if self.eat(T::Finally) && !self.code_block() {
            self.missing("'{' expected");
        }
    }

    /// Whether it is whole.
    fn catch(&mut self) -> bool {
        let start = self.mark();
        self.advance();
        if !self.expect(T::LParen, "'(' expected") {
            return false;
        }
        if !self.catch_parameter() {
            self.missing("Parameter expected");
        }
        if !self.expect(T::RParen, "')' expected") {
            return false;
        }
        let body = self.code_block();
        self.end_scope(start);
        if !body {
            self.missing("'{' expected");
        }
        body
    }

    fn assert_statement(&mut self) {
        self.advance();
        if self.expression().is_none() {
            self.missing("Boolean expression expected");
        } else if self.eat(T::Colon) && self.expression().is_none() {
            self.missing("Expression expected");
        } else {
            self.semicolon();
        }
    }

    /// `String s`, `Point(int x, int y)`, where a pattern can be.
    pub(super) fn is_pattern(&mut self) -> bool {
        let start = self.mark();
        let found = self.starts_pattern();
        self.back_to(start);
        found
    }

    /// Goes past a pattern's type.
    fn starts_pattern(&mut self) -> bool {
        let start = self.at;
        self.pattern_modifiers();
        let modified = self.at > start;
        self.type_info(EAT_LAST_DOT | WILDCARD).is_some() && (self.is(T::Ident) || self.is(T::LParen) && !modified)
    }

    /// `final` and annotations.
    fn pattern_modifiers(&mut self) {
        while self.is(T::Final) || self.is(T::At) && !self.ahead(1).is_some_and(T::is_keyword) {
            if !self.eat(T::Final) {
                self.annotations();
            }
        }
    }

    /// Where [`is_pattern`](Self::is_pattern).
    pub(super) fn pattern(&mut self, var: bool) {
        if !self.deeper() {
            return;
        }
        let start = self.at;
        self.pattern_modifiers();
        let modified = self.at > start;
        self.type_info(EAT_LAST_DOT | WILDCARD | if var { VAR_TYPE } else { 0 });
        let record = self.is(T::LParen) && !modified;
        if record {
            self.record_components();
        }
        if self.is(T::Ident) && !(record && self.is_word("when")) {
            let fixed = self.tokens[start..self.at].iter().any(|t| t.kind == T::Final);
            self.declares(self.at, Declared::Parameter, fixed);
            self.advance();
        }
        self.depth -= 1;
    }

    fn record_components(&mut self) {
        self.advance();
        let mut first = true;
        while !self.is(T::RParen) {
            if !first {
                self.expect(T::Comma, "',' expected");
            }
            if self.next().is_none() {
                break;
            }
            if self.is_pattern() {
                self.pattern(true);
                first = false;
            } else if self.is_word("_") {
                self.advance();
                first = false;
            } else {
                self.type_info(EAT_LAST_DOT | WILDCARD | VAR_TYPE);
                self.missing("Pattern expected");
                if self.is(T::RParen) {
                    break;
                }
                self.advance();
            }
        }
        self.expect(T::RParen, "')' expected");
    }
}
