//! Expressions and statements.

use super::declarations::{
    Annotations, Declared, Destructuring, MODIFIERS, Modifiers, Name, Place,
};
use super::colors::{ACCESS, ARGUMENT, BOLD, CALL, LABEL, MUTABLE};
use super::lexer::{T, hard_keyword};
use super::names::{Note, Used};
use super::types::PARAMETER_NAME_RECOVERY;
use super::{CodeKind, Edge, Parser, Set, set};

pub const EXPRESSION_FIRST: Set = set(&[
    T::Minus, T::Plus, T::MinusMinus, T::PlusPlus, T::Excl, T::ExclExcl, T::ColonColon, T::LPar, T::True, T::False,
    T::Prefix, T::OpenQuote, T::Integer, T::Character, T::Float, T::Null, T::LBrace, T::Fun, T::This, T::Super, T::If,
    T::When, T::Try, T::Object, T::Throw, T::Return, T::Continue, T::Break, T::For, T::While, T::Do, T::Ident, T::At,
    T::LBracket,
]);
pub const EXPRESSION_FOLLOW: Set = set(&[T::LineEnd, T::Arrow, T::Comma, T::RBrace, T::RPar, T::RBracket]);
const STATEMENT_FIRST: Set = EXPRESSION_FIRST
    .or(set(&[T::Fun, T::Val, T::Var, T::Interface, T::Class, T::TypeAlias]))
    .or(MODIFIERS);
/// The keywords a statement starts with, or a new line.
const NEXT_STATEMENT: Set = set(&[
    T::LineEnd, T::True, T::False, T::Null, T::Fun, T::This, T::Super, T::If, T::When, T::Try, T::Object, T::Throw,
    T::Return, T::Continue, T::Break, T::For, T::While, T::Do, T::Val, T::Var, T::Interface, T::Class, T::TypeAlias,
]);
/// An `a < b` isn't a call with type arguments when one of these is in it.
const NOT_TYPE_ARGUMENTS: Set = set(&[
    T::Integer, T::Float, T::Character, T::Prefix, T::OpenQuote, T::Package, T::As, T::TypeAlias, T::Interface,
    T::Class, T::This, T::Val, T::Var, T::Fun, T::For, T::Null, T::True, T::False, T::Is, T::Throw, T::Return,
    T::Break, T::Continue, T::Object, T::If, T::Try, T::Else, T::While, T::Do, T::When, T::RBracket, T::RBrace,
    T::RPar, T::PlusPlus, T::MinusMinus, T::ExclExcl, T::Plus, T::Minus, T::Excl, T::Div, T::Perc, T::LtEq,
    T::EqEqEq, T::ExclEqEqEq, T::EqEq, T::ExclEq, T::AndAnd, T::OrOr, T::SafeAccess, T::Elvis, T::Semicolon,
    T::Range, T::RangeUntil, T::Eq, T::MulEq, T::DivEq, T::PercEq, T::PlusEq, T::MinusEq, T::NotIn, T::NotIs,
    T::ColonColon, T::Colon,
]);
/// These go on with the expression on the line before.
const AFTER_NEWLINE: Set =
    set(&[T::Dot, T::SafeAccess, T::Colon, T::As, T::AsSafe, T::Elvis, T::AndAnd, T::OrOr]);
const WHEN_CONDITION_RECOVERY: Set = set(&[T::RBrace, T::In, T::NotIn, T::Is, T::NotIs, T::Else]);
const TRY_CATCH_RECOVERY: Set = set(&[T::LBrace, T::RBrace, T::Finally, T::Catch]);

const AS: u8 = 0;
const INFIX: u8 = 4;
const IN_OR_IS: u8 = 6;
const ASSIGNMENT: u8 = 11;

/// How tightly an operator binds, 0 the most.
fn precedence(operator: T) -> Option<u8> {
    Some(match operator {
        T::As | T::AsSafe => AS,
        T::Mul | T::Div | T::Perc => 1,
        T::Plus | T::Minus => 2,
        T::Range | T::RangeUntil => 3,
        T::Ident => INFIX,
        soft if soft.is_soft() => INFIX,
        T::Elvis => 5,
        T::In | T::NotIn | T::Is | T::NotIs => IN_OR_IS,
        T::Lt | T::Gt | T::LtEq | T::GtEq => 7,
        T::EqEq | T::ExclEq | T::EqEqEq | T::ExclEqEqEq => 8,
        T::AndAnd => 9,
        T::OrOr => 10,
        T::Eq | T::PlusEq | T::MinusEq | T::MulEq | T::DivEq | T::PercEq => ASSIGNMENT,
        _ => return None,
    })
}

impl Parser<'_> {
    pub fn expression(&mut self) {
        self.expression_or("Expecting an expression");
    }

    fn expression_or(&mut self, message: &'static str) {
        if self.at_set(EXPRESSION_FIRST) {
            self.binary(ASSIGNMENT);
        } else {
            self.missing(message);
        }
    }

    /// Operators that bind at least as tightly as `most` says. Returns how
    /// loosely those after it have to.
    fn binary(&mut self, most: u8) -> u8 {
        let mark = self.mark();
        if !self.deeper() {
            return AS;
        }
        self.prefix();
        let (mut least, mut done) = (AS, false);
        while !self.interrupted() {
            let Some(operator) = self.kind() else { break };
            let Some(next) = precedence(operator).filter(|next| (least..=most).contains(next)) else { break };
            self.note(Note::Use(Used::Infix));
            self.one_token();
            match operator {
                T::As | T::AsSafe => {
                    self.type_ref_alone();
                    least = AS;
                }
                T::Is | T::NotIs => {
                    self.type_ref_alone();
                    least = IN_OR_IS;
                }
                _ => least = self.binary(next - 1),
            }
            self.done();
            done = true;
        }
        if !done {
            self.drop(mark);
        }
        self.depth -= 1;
        least
    }

    /// Whether the expression ends with the line before.
    fn interrupted(&self) -> bool {
        !AFTER_NEWLINE.has_next(self.kind()) && self.newline()
    }

    fn prefix(&mut self) {
        if !self.deeper() {
            return;
        }
        if self.at(T::At) {
            if !self.local_declaration(false, false) {
                self.mark();
                self.annotations(Annotations::DEFAULT);
                self.prefix();
                self.done();
            }
        } else {
            self.join.push(false);
            let label = self.at_label();
            let operator = !label && self.at_set(set(&[T::Minus, T::Plus, T::MinusMinus, T::PlusPlus, T::Excl]));
            if operator {
                self.mark();
                self.one_token();
            }
            self.join.pop();
            if label {
                self.mark();
                self.label_definition();
                self.prefix();
                self.done();
            } else if operator {
                self.prefix();
                self.done();
            } else {
                self.postfix();
            }
        }
        self.depth -= 1;
    }

    /// Whether there was a `::…`.
    fn double_colon(&mut self) -> bool {
        if !self.eat(T::ColonColon) {
            return false;
        }
        if self.eat(T::Class) {
            self.done();
            return true;
        }
        self.note(Note::Use(Used::Reference));
        self.simple_name();
        if self.at(T::Lt) {
            let mark = self.mark();
            if self.try_type_arguments(NOT_TYPE_ARGUMENTS) {
                self.wrong_from(mark, "Type arguments are not allowed");
            } else {
                self.back_to(mark);
            }
        }
        if self.at(T::LPar) && !self.newline() {
            let mark = self.mark();
            self.call_suffix();
            self.wrong_from(
                mark,
                "This syntax is reserved for future use; to call a reference, enclose it in parentheses: (foo::bar)(args)",
            );
        }
        self.done();
        true
    }

    fn postfix(&mut self) {
        let (mut mark, mut done) = (self.mark(), false);
        let name = self.at(T::Ident).then_some(self.at);
        let mut right = if self.at(T::ColonColon) {
            self.mark();
            self.double_colon()
        } else {
            self.atom()
        };
        if let Some(name) = name {
            let word = &self.text[self.tokens[name].start..self.tokens[name].end];
            if (self.inside.lambda && word == "it") || (self.inside.accessor && word == "field") {
                self.styled.push((name..name + 1, BOLD));
                if word == "field" && self.inside.mutable {
                    self.styled.push((name..name + 1, MUTABLE));
                }
            }
        }
        while !self.interrupted() {
            if self.at(T::LBracket) {
                self.elements(false, "Expecting an index element");
            } else if self.call_suffix() {
                if let Some(name) = name.filter(|_| !done) {
                    self.styled.push((name..name + 1, CALL));
                }
            } else if self.at(T::Dot) || self.at(T::SafeAccess) {
                self.advance();
                if !right {
                    if !done {
                        self.drop(mark);
                    }
                    (mark, done) = (self.mark(), false);
                    right = self.atom();
                    continue;
                }
                self.selector();
            } else if self.at_set(set(&[T::PlusPlus, T::MinusMinus, T::ExclExcl])) {
                self.one_token();
            } else {
                // `A??::b`.
                let mut quests = 0;
                if self.at(T::Quest) {
                    quests = 1;
                    while self.ahead(quests) == Some(T::Quest) {
                        quests += 1;
                    }
                    if self.ahead(quests) != Some(T::ColonColon) {
                        quests = 0;
                    }
                }
                for _ in 0..quests {
                    self.advance();
                }
                if !self.double_colon() {
                    break;
                }
            }
            self.done();
            done = true;
        }
        if !done {
            self.drop(mark);
        }
    }

    fn selector(&mut self) {
        let mark = self.mark();
        let name = self.at(T::Ident).then_some(self.at);
        self.note(Note::Use(Used::Member));
        self.atom();
        let call = !self.newline() && self.call_suffix();
        if let Some(name) = name {
            self.styled.push((name..name + 1, if call { CALL } else { ACCESS }));
        }
        self.done_if(mark, call);
    }

    fn call_suffix(&mut self) -> bool {
        if self.lambda_arguments() {
            return true;
        }
        if self.at(T::LPar) {
            self.value_arguments();
        } else if self.at(T::Lt) {
            let mark = self.mark();
            if !self.try_type_arguments(NOT_TYPE_ARGUMENTS) {
                self.back_to(mark);
                return false;
            }
            self.done();
            if !self.newline() && self.at(T::LPar) {
                self.value_arguments();
            }
        } else {
            return false;
        }
        self.lambda_arguments();
        true
    }

    fn lambda_arguments(&mut self) -> bool {
        if self.by.is_some_and(|depth| self.newlines.len() <= depth) {
            return false;
        }
        let mut any = false;
        loop {
            let mark = self.mark();
            if !self.annotated_lambda(false) {
                self.drop(mark);
                return any;
            }
            self.done();
            any = true;
        }
    }

    /// `label@ { … }`. With `block`, one without parameters is a block.
    fn annotated_lambda(&mut self, block: bool) -> bool {
        let annotated = self.mark();
        let annotations = self.annotations(Annotations::DEFAULT);
        let labeled = self.mark();
        let label = self.at_label();
        if label {
            self.label_definition();
        }
        if !self.at(T::LBrace) {
            self.back_to(annotated);
            return false;
        }
        self.function_literal(block, true);
        self.done_if(labeled, label);
        self.done_if(annotated, annotations);
        true
    }

    pub fn at_label(&mut self) -> bool {
        (self.at(T::Ident) && self.raw(1) == Some(T::At)) || self.at(T::At)
    }

    /// A node of the next token.
    fn one_token(&mut self) {
        self.mark();
        self.advance();
        self.done();
    }

    fn atom(&mut self) -> bool {
        match self.kind() {
            Some(T::LPar) => self.parenthesized(),
            Some(T::LBracket) => self.elements(true, "Expecting an element"),
            Some(T::This) => {
                self.mark();
                self.one_token();
                self.label_reference();
                self.done();
            }
            Some(T::Super) => self.super_(),
            Some(T::Object) => {
                self.mark();
                self.mark();
                self.object();
                self.done();
                self.done();
            }
            Some(T::Throw) => {
                self.mark();
                self.advance();
                self.expression();
                self.done();
            }
            Some(T::Return) => {
                self.mark();
                self.advance();
                self.label_reference();
                if self.at_set(EXPRESSION_FIRST) && !self.at(T::LineEnd) {
                    self.expression();
                }
                self.done();
            }
            Some(T::Continue | T::Break) => {
                self.mark();
                self.advance();
                self.label_reference();
                self.done();
            }
            Some(T::If) => self.if_(),
            Some(T::When) => self.when(),
            Some(T::Try) => self.try_(),
            Some(T::For) => self.for_(),
            Some(T::While) => {
                self.mark();
                self.advance();
                self.condition();
                self.loop_body();
                self.done();
            }
            Some(T::Do) => {
                self.mark();
                self.advance();
                if !self.at(T::While) {
                    self.loop_body();
                }
                if self.expect(T::While, "Expecting 'while' followed by a post-condition") {
                    self.condition();
                }
                self.done();
            }
            Some(T::Ident) => {
                let context = self.at(T::Context) && self.ahead(1) == Some(T::LPar);
                if !context || !self.local_declaration(true, false) {
                    self.note(Note::Use(Used::Name));
                    self.simple_name();
                }
            }
            Some(T::LBrace) => self.function_literal(false, true),
            Some(T::Prefix | T::OpenQuote) => self.string(),
            Some(T::True | T::False | T::Integer | T::Character | T::Float | T::Null) => self.one_token(),
            Some(T::Class | T::Interface | T::Fun | T::Val | T::Var | T::TypeAlias) => {
                let newline = self.newline();
                return self.local_declaration(newline, false) || self.no_element();
            }
            _ => return self.no_element(),
        }
        true
    }

    fn no_element(&mut self) -> bool {
        self.missing_or_wrong("Expecting an element", EXPRESSION_FOLLOW.or(set(&[T::LongTemplateEnd])));
        false
    }

    fn string(&mut self) {
        self.mark();
        if self.at(T::Prefix) {
            self.one_token();
        }
        self.advance();
        while !self.eof() && !self.at(T::ClosingQuote) && !self.at(T::Dangling) {
            self.string_part();
        }
        if self.at(T::Dangling) {
            self.wrong("Expecting '\"'", 1);
        } else {
            self.expect(T::ClosingQuote, "Expecting '\"'");
        }
        self.done();
    }

    fn string_part(&mut self) {
        if self.at(T::StringPart) || self.at(T::Escape) {
            return self.one_token();
        }
        if self.at(T::ShortTemplate) {
            self.mark();
            self.advance();
            if self.at(T::This) {
                self.one_token();
            } else if let Some(keyword) = hard_keyword(self.word()) {
                self.kinds[self.at] = keyword;
                self.wrong("Keyword cannot be used as a reference", 1);
            } else {
                self.mark();
                self.note(Note::Use(Used::Name));
                self.expect(T::Ident, "Expecting a name");
                self.done();
            }
            return self.done();
        }
        if !self.at(T::LongTemplate) {
            return self.wrong("Unexpected token in a string template", 1);
        }
        self.mark();
        self.advance();
        while !self.eof() {
            let before = self.at;
            self.expression();
            if self.eat(T::LongTemplateEnd) {
                break;
            }
            self.missing("Expecting '}'");
            if before == self.at {
                self.advance();
            }
        }
        self.done();
    }

    fn when(&mut self) {
        let start = self.at;
        self.mark();
        self.advance();
        self.in_newlines(false, |p| {
            if p.eat(T::LPar) {
                let start = p.mark();
                let not_before = set(&[T::Eq, T::RPar]);
                p.modifiers_of(&mut None, Set::NONE, Annotations::DEFAULT, not_before, false);
                if p.at(T::Val) || p.at(T::Var) {
                    p.property(Place::Local);
                    p.declared(start, Edge::DocComment);
                } else {
                    p.back_to(start);
                    p.expression();
                }
                p.expect(T::RPar, "Expecting ')'");
            }
        });
        self.in_newlines(true, |p| {
            if p.expect(T::LBrace, "Expecting '{'") {
                while !p.eof() && !p.at(T::RBrace) {
                    p.when_entry();
                }
                p.expect(T::RBrace, "Expecting '}'");
            }
        });
        self.scope_ends(start);
        self.done();
    }

    fn when_entry(&mut self) {
        self.mark();
        if self.eat(T::Else) {
            self.when_guard();
            if !self.at(T::Arrow) {
                self.wrong_until("Expecting '->'", set(&[T::Arrow, T::LBrace, T::RBrace, T::LineEnd]));
            }
            if self.eat(T::Arrow) {
                self.when_result();
            } else if self.at(T::LBrace) {
                self.control_body();
            } else if !self.at_set(WHEN_CONDITION_RECOVERY) {
                self.wrong("Expecting '->'", 1);
            }
        } else {
            loop {
                while self.at(T::Comma) {
                    self.wrong("Expecting a when-condition", 1);
                }
                self.when_condition();
                if !self.eat(T::Comma) || self.at(T::Arrow) {
                    break;
                }
            }
            self.when_guard();
            self.expect_or(T::Arrow, "Expecting '->'", WHEN_CONDITION_RECOVERY);
            self.when_result();
        }
        self.done();
        self.eat(T::Semicolon);
    }

    fn when_result(&mut self) {
        if self.at_set(WHEN_CONDITION_RECOVERY) {
            self.missing("Expecting an element");
        } else {
            self.control_body();
        }
    }

    fn when_condition(&mut self) {
        const RECOVERY: Set = WHEN_CONDITION_RECOVERY.or(set(&[T::Arrow, T::Dot]));
        self.mark();
        self.in_newlines(false, |p| match p.kind() {
            Some(T::In | T::NotIn) => {
                p.one_token();
                if p.at_set(RECOVERY) {
                    p.missing("Expecting an element");
                } else {
                    p.expression();
                }
            }
            Some(T::Is | T::NotIs) => {
                p.advance();
                if p.at_set(RECOVERY) {
                    p.missing("Expecting a type");
                } else {
                    p.type_ref();
                }
            }
            Some(T::RBrace | T::Else | T::Arrow | T::Dot) => {
                p.missing("Expecting an expression, is-condition or in-condition");
            }
            _ => p.expression(),
        });
        self.done();
    }

    fn when_guard(&mut self) {
        if self.at(T::AndAnd) {
            self.wrong_until(
                "Unexpected '&&', use 'if' to introduce additional conditions; see https://kotl.in/guards-in-when",
                set(&[T::LBrace, T::RBrace, T::Arrow]),
            );
        } else if self.at(T::If) {
            self.mark();
            self.advance();
            self.expression();
            self.done();
        }
    }

    /// `[…]`.
    fn elements(&mut self, can_be_empty: bool, message: &'static str) {
        self.mark();
        self.in_newlines(false, |p| {
            p.advance();
            if !can_be_empty && p.at(T::RBracket) {
                p.missing(message);
            }
            while !p.at(T::RBracket) {
                p.expression_or(message);
                if !p.eat(T::Comma) {
                    break;
                }
            }
            p.expect(T::RBracket, "Expecting ']'");
        });
        self.done();
    }

    pub fn contract_effects(&mut self) {
        self.mark();
        self.expect(T::LBracket, "Expecting '['");
        self.in_newlines(true, |p| {
            loop {
                if p.at(T::Comma) {
                    p.wrong("Expecting a contract effect", 1);
                }
                if p.at(T::RBracket) {
                    break;
                }
                p.mark();
                p.expression();
                p.done();
                if !p.eat(T::Comma) {
                    break;
                }
            }
            p.expect(T::RBracket, "Expecting ']'");
        });
        self.done();
    }

    pub fn simple_name(&mut self) {
        self.mark();
        self.expect(T::Ident, "Expecting an identifier");
        self.done();
    }

    /// With `expression`, only a function without a name.
    fn local_declaration(&mut self, expression: bool, script: bool) -> bool {
        let mark = self.mark();
        let mut modifiers = Modifiers::default();
        self.modifiers_of(&mut Some(&mut modifiers), MODIFIERS, Annotations::DEFAULT, Set::NONE, true);
        let declared = if expression {
            (self.kind() == Some(T::Fun) && self.function(true)).then_some(Declared::Other)
        } else if self.kind() == Some(T::Object) && matches!(self.ahead(1), Some(T::Colon | T::LBrace)) {
            // An object expression.
            None
        } else {
            self.declaration(&modifiers, Name::Required, if script { Place::Script } else { Place::Local })
        };
        match declared {
            Some(declared) => {
                self.declared(mark, if declared == Declared::Property { Edge::DocComment } else { Edge::Comments });
                true
            }
            None => {
                self.back_to(mark);
                false
            }
        }
    }

    /// `{ … }`: a lambda, which is parsed later with `later`.
    pub fn function_literal(&mut self, prefer_block: bool, later: bool) {
        if !self.deeper() {
            return;
        }
        let (whole, open) = (self.mark(), self.at);
        let literal = self.mark();
        let outside = self.inside;
        self.in_newlines(true, |p| {
            p.style(1, BOLD);
            p.advance();
            let parameters = match p.kind() {
                Some(T::Arrow) => {
                    p.mark();
                    p.done();
                    p.style(1, BOLD);
                    p.advance();
                    true
                }
                Some(T::Ident | T::Colon | T::LPar | T::LBracket) => {
                    let mark = p.mark();
                    let sure = matches!(p.ahead(1), Some(T::Comma | T::Colon));
                    p.lambda_parameters();
                    if p.at(T::Arrow) {
                        p.style(1, BOLD);
                        p.advance();
                        p.drop(mark);
                        true
                    } else if sure && p.at(T::RBrace) {
                        p.drop(mark);
                        p.expect(T::Arrow, "An -> is expected");
                        true
                    } else {
                        p.back_to(mark);
                        false
                    }
                }
                _ => false,
            };
            if !parameters && prefer_block {
                // Not the lambda's `{`.
                p.unstyle(open);
                p.drop(literal);
                p.statements(false);
                p.expect(T::RBrace, "Expecting '}'");
                p.done();
            } else if later {
                p.code(whole, open, CodeKind::Lambda);
            } else {
                p.inside.lambda |= !parameters;
                p.mark();
                p.statements(false);
                p.done();
                if p.at(T::RBrace) {
                    p.style(1, BOLD);
                }
                p.expect(T::RBrace, "Expecting '}'");
                p.done();
                p.done();
            }
        });
        self.inside = outside;
        self.depth -= 1;
    }

    fn lambda_parameters(&mut self) {
        const FOLLOW: Set = set(&[T::Arrow, T::Comma, T::Colon]);
        self.mark();
        while !self.eof() && !self.at(T::Arrow) {
            self.mark();
            if self.at(T::Colon) {
                self.missing("Expecting parameter name");
            } else if self.at(T::LPar) || self.at(T::LBracket) {
                self.mark();
                self.destructuring(FOLLOW, FOLLOW.or(PARAMETER_NAME_RECOVERY), self.short_or_val());
                self.done();
            } else {
                self.note(Note::Parameter);
                self.expect_or(T::Ident, "Expecting parameter name", set(&[T::Arrow]));
            }
            if self.eat(T::Colon) {
                self.type_ref_or(set(&[T::Arrow, T::Comma]));
            }
            self.done();
            if self.at(T::Arrow) {
                break;
            }
            if !self.eat(T::Comma) {
                self.missing("Expecting '->' or ','");
                break;
            }
        }
        self.done();
    }

    fn short_or_val(&self) -> Destructuring {
        if self.ahead(1) == Some(T::Val) { Destructuring::ValOnly } else { Destructuring::Short { mutable: false } }
    }

    pub fn statements(&mut self, script: bool) {
        const MESSAGE: &str = "Unexpected tokens (use ';' to separate expressions on the same line)";
        while self.eat(T::Semicolon) {}
        while !self.eof() && !self.at(T::RBrace) {
            if !self.at_set(STATEMENT_FIRST) {
                self.wrong("Expecting an element", 1);
            }
            if self.at_set(STATEMENT_FIRST) {
                self.statement(script);
            }
            if self.at(T::Semicolon) {
                while self.eat(T::Semicolon) {}
            } else if self.at(T::RBrace) {
                break;
            } else if !script && !self.newline() {
                if self.at_set(NEXT_STATEMENT) {
                    self.missing(MESSAGE);
                } else {
                    self.wrong_until(MESSAGE, set(&[T::LineEnd, T::LBrace, T::RBrace]));
                }
            }
        }
    }

    fn statement(&mut self, script: bool) {
        if self.local_declaration(false, script) {
            return;
        }
        if !self.at_set(EXPRESSION_FIRST) {
            self.wrong("Expecting a statement", 1);
        } else if script {
            self.mark();
            self.block_expression();
            self.done();
        } else {
            self.block_expression();
        }
    }

    /// One that annotations on a line of their own can be before.
    fn block_expression(&mut self) {
        while self.at(T::At) {
            let mark = self.mark();
            self.annotations(Annotations::DEFAULT);
            if !self.newline() {
                self.back_to(mark);
                break;
            }
        }
        self.expression();
    }

    fn for_(&mut self) {
        let start = self.at;
        self.mark();
        self.advance();
        if self.expect_or(T::LPar, "Expecting '(' to open a loop range", EXPRESSION_FIRST) {
            self.in_newlines(false, |p| {
                if p.at(T::RPar) {
                    p.missing("Expecting a variable name");
                } else {
                    p.loop_variable();
                    if p.expect_or(T::In, "Expecting 'in'", set(&[T::LPar, T::LBrace, T::RPar])) {
                        p.mark();
                        p.expression();
                        p.done();
                    }
                }
                p.expect(T::RPar, "Expecting ')'");
            });
        }
        self.loop_body();
        self.scope_ends(start);
        self.done();
    }

    fn loop_variable(&mut self) {
        const FOLLOW: Set = set(&[T::In, T::LBrace]);
        self.mark();
        if !self.at(T::In) {
            self.modifiers(set(&[T::In, T::RPar, T::Colon]));
        }
        if self.at(T::Val) || self.at(T::Var) {
            self.advance();
        }
        if self.at(T::LPar) || self.at(T::LBracket) {
            self.mark();
            self.destructuring(FOLLOW, FOLLOW.or(PARAMETER_NAME_RECOVERY), self.short_or_val());
            self.done();
        } else {
            self.note(Note::Parameter);
            self.expect_or(T::Ident, "Expecting a variable name", set(&[T::Colon, T::In]));
            if self.eat(T::Colon) {
                self.type_ref_or(set(&[T::In]));
            }
        }
        self.done();
    }

    fn control_body(&mut self) {
        if !self.annotated_lambda(true) {
            self.block_expression();
        }
    }

    fn loop_body(&mut self) {
        self.mark();
        if !self.at(T::Semicolon) {
            self.control_body();
        }
        self.done();
    }

    fn try_(&mut self) {
        self.mark();
        self.advance();
        self.block();
        let mut ends = false;
        while self.at(T::Catch) {
            ends = true;
            let start = self.at;
            self.mark();
            self.advance();
            if self.at_set(TRY_CATCH_RECOVERY) {
                self.missing("Expecting exception variable declaration");
            } else {
                self.mark();
                self.expect_or(T::LPar, "Expecting '('", TRY_CATCH_RECOVERY);
                if self.at_set(TRY_CATCH_RECOVERY) {
                    self.missing("Expecting exception variable declaration");
                } else {
                    self.value_parameter(true);
                    self.eat(T::Comma);
                    self.expect_or(T::RPar, "Expecting ')'", TRY_CATCH_RECOVERY);
                }
                self.done();
            }
            if self.at(T::LBrace) {
                self.block();
            } else {
                self.missing("Expecting a block: { ... }");
            }
            self.scope_ends(start);
            self.done();
        }
        if self.at(T::Finally) {
            ends = true;
            self.mark();
            self.advance();
            self.block();
            self.done();
        }
        if !ends {
            self.missing("Expecting 'catch' or 'finally'");
        }
        self.done();
    }

    fn if_(&mut self) {
        self.mark();
        self.advance();
        self.condition();
        self.mark();
        if !self.at(T::Else) && !self.at(T::Semicolon) {
            self.control_body();
        }
        if self.at(T::Semicolon) && self.ahead(1) == Some(T::Else) {
            self.advance();
        }
        self.done();
        if self.at(T::Else) && self.ahead(1) != Some(T::Arrow) {
            self.advance();
            self.loop_body();
        }
        self.done();
    }

    fn condition(&mut self) {
        self.in_newlines(false, |p| {
            if p.expect_or(T::LPar, "Expecting a condition in parentheses '(...)'", EXPRESSION_FIRST) {
                p.mark();
                p.expression();
                p.done();
                p.expect(T::RPar, "Expecting ')");
            }
        });
    }

    /// The `@label` right after `return` and the like.
    fn label_reference(&mut self) {
        if !self.at(T::At) || self.newline() {
            return;
        }
        if self.raw(-1).is_some_and(T::is_blank) {
            self.missing("There should be no space or comments before '@' in label reference");
        }
        if self.raw(1) != Some(T::Ident) {
            return self.wrong("Label must be named", 1);
        }
        self.mark();
        self.style(2, LABEL);
        self.advance();
        self.advance();
        self.done();
    }

    pub fn label_definition(&mut self) {
        if self.at(T::At) {
            return self.wrong("Expecting identifier before '@' in label definition", 1);
        }
        self.mark();
        self.style(2, LABEL);
        self.advance();
        self.advance();
        self.done();
    }

    fn parenthesized(&mut self) {
        self.mark();
        self.in_newlines(false, |p| {
            p.advance();
            p.expression();
            p.expect(T::RPar, "Expecting ')'");
        });
        self.done();
    }

    fn super_(&mut self) {
        self.mark();
        self.one_token();
        if self.at(T::Lt) {
            let mark = self.mark();
            self.in_newlines(false, |p| {
                p.advance();
                p.type_ref();
                if p.eat(T::Gt) { p.drop(mark) } else { p.back_to(mark) }
            });
        }
        self.label_reference();
        self.done();
    }

    pub fn value_arguments(&mut self) {
        self.value_arguments_of(false);
    }

    pub fn value_arguments_of(&mut self, annotation: bool) {
        self.mark();
        self.in_newlines(false, |p| {
            if !p.expect_or(T::LPar, "Expecting an argument list", EXPRESSION_FOLLOW) {
                return;
            }
            while !p.at(T::RPar) {
                p.value_argument(annotation);
                if p.at(T::Colon) && p.ahead(1) == Some(T::Ident) {
                    p.wrong("Unexpected type specification", 2);
                }
                if p.eat(T::Comma) {
                    continue;
                }
                if !p.at_set(EXPRESSION_FIRST) {
                    break;
                }
                p.missing("Expecting ','");
            }
            p.expect_or(T::RPar, "Expecting ')'", EXPRESSION_FOLLOW);
        });
        self.done();
    }

    fn value_argument(&mut self, annotation: bool) {
        self.mark();
        if self.at(T::Ident) && self.ahead(1) == Some(T::Eq) {
            let start = self.at;
            self.one_token();
            self.advance();
            if !annotation {
                self.style_from(start, ARGUMENT);
            }
        }
        self.eat(T::Mul);
        self.expression_or("Expecting an argument");
        self.done();
    }
}
