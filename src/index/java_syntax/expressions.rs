//! `PrattExpressionParser`.

use super::Parser;
use super::declarations::List;
use super::lexer::T;
use super::references::{CONJUNCTIONS, EAT_LAST_DOT, ELLIPSIS, INCOMPLETE_ANNO, Reference, WILDCARD};

/// What an expression is, as far as it matters to what can follow it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Expr {
    Reference,
    This,
    Call,
    New,
    Other,
}

/// Where a qualified name was tried as a type before, and isn't one.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Break {
    /// `.class` at this token.
    Class(usize),
    /// `.this` or `.super` at this token.
    This(usize),
    /// `[]`.
    Brackets,
}

/// How strongly operators bind, the strongest first.
const ADDITIVE: u8 = 3;
const CONDITIONAL: u8 = 12;
const ASSIGNMENT: u8 = 13;

fn precedence(operator: T) -> Option<u8> {
    use T::*;
    Some(match operator {
        Star | Slash | Percent => 2,
        Plus | Minus => ADDITIVE,
        LtLt | GtGt | GtGtGt => 4,
        Lt | Gt | Le | Ge | Instanceof => 5,
        EqEq | Ne => 6,
        And => 7,
        Xor => 8,
        Or => 9,
        AndAnd => 10,
        OrOr => 11,
        Quest => CONDITIONAL,
        Eq | StarEq | SlashEq | PercentEq | PlusEq | MinusEq | LtLtEq | GtGtEq | GtGtGtEq | AndEq | OrEq | XorEq => ASSIGNMENT,
        _ => return None,
    })
}

impl Parser<'_> {
    /// None when no expression is there.
    pub(super) fn expression(&mut self) -> Option<Expr> {
        self.expression_up_to(ASSIGNMENT, true)
    }

    /// What a `case` has before its `->`.
    pub(super) fn expression_without_lambda(&mut self) -> Option<Expr> {
        self.expression_up_to(ASSIGNMENT, false)
    }

    pub(super) fn conditional(&mut self) -> Option<Expr> {
        self.expression_up_to(CONDITIONAL, false)
    }

    fn expression_up_to(&mut self, most: u8, lambda: bool) -> Option<Expr> {
        if !self.deeper() {
            return None;
        }
        let expr = self.binary(most, lambda);
        self.depth -= 1;
        expr
    }

    fn binary(&mut self, most: u8, lambda: bool) -> Option<Expr> {
        let start = self.at;
        let mut left = self.unary(lambda)?;
        while let Some(operator) = self.operator() {
            let Some(precedence) = precedence(operator).filter(|p| *p <= most) else { break };
            match precedence {
                ASSIGNMENT => {
                    self.writes(start, operator != T::Eq);
                    self.advance_operator(operator);
                    if self.expression_up_to(ASSIGNMENT, lambda).is_none() {
                        self.missing("Expression expected");
                    }
                }
                CONDITIONAL => self.conditional_branches(lambda),
                _ if operator == T::Instanceof => {
                    self.advance();
                    if self.is_pattern() {
                        self.pattern(false);
                    } else if self.type_info(EAT_LAST_DOT | WILDCARD).is_none() {
                        self.missing("Type expected");
                    }
                }
                _ => loop {
                    self.advance_operator(operator);
                    if self.expression_up_to(precedence - 1, lambda).is_none() {
                        self.missing("Expression expected");
                    }
                    if self.operator() != Some(operator) {
                        break;
                    }
                },
            }
            left = Expr::Other;
        }
        Some(left)
    }

    fn conditional_branches(&mut self, lambda: bool) {
        self.advance();
        if self.expression_up_to(ASSIGNMENT, lambda).is_none() {
            self.missing("Expression expected");
            return;
        }
        if self.expect(T::Colon, "':' expected") && self.expression_up_to(CONDITIONAL, lambda).is_none() {
            self.missing("Expression expected");
        }
    }

    /// The next token, or the operator that it and those right after it are:
    /// `>>`, `>=`.
    fn operator(&self) -> Option<T> {
        let kind = self.next()?;
        if kind != T::Gt {
            return Some(kind);
        }
        let joined = |n: usize| {
            let token = self.tokens.get(self.at + n)?;
            (self.tokens[self.at + n - 1].end == token.start).then_some(token.kind)
        };
        Some(match joined(1) {
            Some(T::Gt) => match joined(2) {
                Some(T::Gt) if joined(3) == Some(T::Eq) => T::GtGtGtEq,
                Some(T::Gt) => T::GtGtGt,
                Some(T::Eq) => T::GtGtEq,
                _ => T::GtGt,
            },
            Some(T::Eq) => T::Ge,
            _ => T::Gt,
        })
    }

    fn advance_operator(&mut self, operator: T) {
        self.advance_by(match operator {
            T::GtGtGtEq => 4,
            T::GtGtGt | T::GtGtEq => 3,
            T::GtGt | T::Ge => 2,
            _ => 1,
        });
    }

    fn unary(&mut self, lambda: bool) -> Option<Expr> {
        if !self.deeper() {
            return None;
        }
        let expr = self.unary_at(lambda);
        self.depth -= 1;
        expr
    }

    fn unary_at(&mut self, lambda: bool) -> Option<Expr> {
        match self.next()? {
            kind @ (T::PlusPlus | T::MinusMinus | T::Plus | T::Minus | T::Tilde | T::Not) => {
                self.advance();
                let start = self.at;
                if self.unary(lambda).is_none() {
                    self.missing("Expression expected");
                } else if matches!(kind, T::PlusPlus | T::MinusMinus) {
                    self.writes(start, true);
                }
                Some(Expr::Other)
            }
            T::LParen => {
                let start = self.mark();
                self.advance();
                let cast = self.type_info(EAT_LAST_DOT | WILDCARD | CONJUNCTIONS | INCOMPLETE_ANNO);
                if let Some(cast) = cast
                    && self.eat(T::RParen)
                    && (cast.primitive || !self.is_any(&[T::PlusPlus, T::MinusMinus, T::Plus, T::Minus]))
                {
                    if self.unary(lambda).is_some() {
                        return Some(Expr::Other);
                    }
                    if cast.parameterized {
                        self.missing("Expression expected");
                        return Some(Expr::Other);
                    }
                }
                self.back_to(start);
                self.postfix(lambda)
            }
            T::Switch => {
                self.with_condition(true);
                Some(Expr::Other)
            }
            _ => self.postfix(lambda),
        }
    }

    fn postfix(&mut self, lambda: bool) -> Option<Expr> {
        let start = self.at;
        let mut expr = self.primary(None, lambda)?;
        if self.is_any(&[T::PlusPlus, T::MinusMinus]) {
            self.writes(start, true);
        }
        while self.eat_any(&[T::PlusPlus, T::MinusMinus]) {
            expr = Expr::Other;
        }
        Some(expr)
    }

    fn primary(&mut self, tried: Option<Break>, lambda: bool) -> Option<Expr> {
        let start = self.mark();
        let mut expr = self.primary_start(lambda)?;
        loop {
            match self.next() {
                Some(T::Dot) => {
                    let dot = self.mark();
                    self.advance();
                    self.annotations();
                    let at = self.at;
                    match self.next() {
                        Some(T::Class) if expr == Expr::Reference => {
                            if tried == Some(Break::Class(at)) {
                                self.missing("Identifier expected");
                                return Some(expr);
                            }
                            self.back_to(start);
                            match self.class_access() {
                                Some(found) if self.at >= at => expr = found,
                                _ => {
                                    self.back_to(start);
                                    return self.primary(Some(Break::Class(at)), lambda);
                                }
                            }
                        }
                        Some(T::New) => {
                            self.new_expression();
                            expr = Expr::New;
                        }
                        Some(T::Super) if self.ahead(1) == Some(T::LParen) => {
                            self.advance();
                            expr = Expr::Reference;
                        }
                        Some(kind @ (T::This | T::Super)) if expr == Expr::Reference => {
                            if tried == Some(Break::This(at)) {
                                self.back_to(dot);
                                return Some(expr);
                            }
                            self.back_to(start);
                            let name = self.reference(Reference { parameters: true, ..Reference::default() });
                            if !(name && self.is(T::Dot) && self.at == dot.at && self.ahead(1) == Some(kind)) {
                                self.back_to(start);
                                return self.primary(Some(Break::This(at)), lambda);
                            }
                            self.advance_by(2);
                            expr = if kind == T::This { Expr::This } else { Expr::Other };
                        }
                        _ => {
                            self.type_arguments(false, false);
                            if !self.eat_any(&[T::Ident, T::Super]) {
                                self.back_to(dot);
                                self.advance();
                                self.type_arguments(false, false);
                                self.missing("Identifier expected");
                                return Some(Expr::Reference);
                            }
                            if self.tokens[self.at - 1].kind == T::Ident {
                                let of = dot.at.checked_sub(1).filter(|of| expr == Expr::Reference && self.tokens[*of].kind == T::Ident);
                                self.uses_member(expr == Expr::This, of);
                            }
                            expr = Expr::Reference;
                        }
                    }
                }
                Some(T::LParen) if expr == Expr::Reference => {
                    self.argument_list();
                    expr = Expr::Call;
                }
                Some(T::LBracket) if tried != Some(Break::Brackets) => {
                    self.advance();
                    if self.is(T::RBracket) && expr == Expr::Reference {
                        let at = self.at;
                        self.back_to(start);
                        match self.class_access() {
                            Some(found) if self.at > at => expr = found,
                            _ => {
                                self.back_to(start);
                                return self.primary(Some(Break::Brackets), lambda);
                            }
                        }
                        continue;
                    }
                    if self.expression_up_to(ASSIGNMENT, lambda).is_none() {
                        self.missing("Expression expected");
                        return Some(Expr::Other);
                    }
                    if !self.expect(T::RBracket, "']' expected") {
                        return Some(Expr::Other);
                    }
                    expr = Expr::Other;
                }
                Some(T::DoubleColon) => {
                    self.method_reference();
                    return Some(Expr::Other);
                }
                _ => return Some(expr),
            }
        }
    }

    fn primary_start(&mut self, lambda: bool) -> Option<Expr> {
        let kind = self.next()?;
        if kind.is_literal() {
            self.advance();
            return Some(Expr::Other);
        }
        match kind {
            T::LBrace => {
                self.array_initializer(false);
                return Some(Expr::Other);
            }
            T::New => {
                self.new_expression();
                return Some(Expr::New);
            }
            T::LParen => {
                if lambda && self.lambda_in_parens() {
                    return Some(Expr::Other);
                }
                self.advance();
                let inner = self.expression_up_to(ASSIGNMENT, lambda);
                if inner.is_none() {
                    self.missing("Expression expected");
                }
                if !self.eat(T::RParen) && inner.is_some() {
                    self.missing("')' expected");
                }
                return Some(Expr::Other);
            }
            _ => {}
        }
        let start = self.mark();
        if kind.is_primitive() || matches!(kind, T::Ident | T::At) {
            if let Some(found) = self.type_info(0) {
                let class_optional = found.primitive || found.array;
                if (class_optional || !found.errors && found.parameterized) && self.after_type(class_optional) {
                    return Some(Expr::Other);
                }
            }
            self.back_to(start);
        }
        self.annotations();
        if self.is(T::Var) {
            self.remap(T::Ident);
        }
        if self.is(T::Ident) {
            if lambda && self.ahead(1) == Some(T::Arrow) {
                return self.lambda(false).then_some(Expr::Other);
            }
            self.advance();
            self.uses_name();
            return Some(Expr::Reference);
        }
        self.back_to(start);
        if self.is(T::Lt) && !(self.type_arguments(false, false) && self.is_any(&[T::This, T::Super])) {
            self.back_to(start);
            return None;
        }
        let this = self.is(T::This);
        if !self.eat_any(&[T::This, T::Super]) {
            return None;
        }
        Some(if self.is(T::LParen) {
            Expr::Reference
        } else if this {
            Expr::This
        } else {
            Expr::Other
        })
    }

    /// `int[].class`, `String[]::new`.
    fn class_access(&mut self) -> Option<Expr> {
        let start = self.mark();
        let primitive = self.next().is_some_and(T::is_primitive);
        self.type_info(0)?;
        if self.after_type(primitive) {
            return Some(Expr::Other);
        }
        self.back_to(start);
        None
    }

    /// `.class` or `::name` after a type.
    fn after_type(&mut self, class_optional: bool) -> bool {
        match self.next() {
            Some(T::Dot) => {
                if self.ahead(1) == Some(T::Class) && self.at + 1 < self.stop {
                    self.advance_by(2);
                } else if class_optional {
                    self.missing(".class expected");
                } else {
                    return false;
                }
                true
            }
            Some(T::DoubleColon) => {
                self.method_reference();
                true
            }
            _ => false,
        }
    }

    fn method_reference(&mut self) {
        let of = self.at.checked_sub(1).filter(|of| self.tokens[*of].kind == T::Ident);
        self.advance();
        self.type_arguments(false, false);
        if !self.eat_any(&[T::Ident, T::New]) {
            self.missing("Identifier expected");
        } else if let Some(of) = of.filter(|_| self.tokens[self.at - 1].kind == T::Ident) {
            self.uses_method_reference(of);
        }
    }

    fn new_expression(&mut self) {
        self.advance();
        self.type_arguments(false, true);
        let start = self.mark();
        self.annotations();
        let class = self.is(T::Ident);
        if class {
            self.back_to(start);
            if !self.reference(Reference { eat_last_dot: true, parameters: true, new: true, diamonds: true, ..Reference::default() }) {
                self.missing("Identifier expected");
                return;
            }
        } else if self.next().is_some_and(T::is_primitive) {
            self.advance();
        } else {
            self.missing("Identifier expected");
            return;
        }
        if class && self.is(T::LParen) {
            let arguments = self.at;
            self.argument_list();
            let arguments = arguments..self.at;
            if self.is(T::LBrace) {
                let (header, body) = (start.at..arguments.start, self.at);
                self.anonymous_body();
                self.class_known(header, body, false);
                self.anonymous_region(start.at, arguments);
            }
            return;
        }
        let before = self.mark();
        self.annotations();
        if !self.is(T::LBracket) {
            self.back_to(before);
            self.missing(if class { "'(' or '[' expected" } else { "'[' expected" });
            return;
        }
        let (mut brackets, mut sizes) = (0, 0);
        loop {
            let before = self.mark();
            self.annotations();
            if !self.eat(T::LBracket) {
                self.back_to(before);
                break;
            }
            if brackets == sizes && self.expression().is_some() {
                sizes += 1;
            }
            brackets += 1;
            if !self.expect(T::RBracket, "']' expected") {
                return;
            }
        }
        if sizes == 0 {
            if self.is(T::LBrace) {
                self.array_initializer(false);
            } else {
                self.missing("Array initializer expected");
            }
        }
    }

    pub(super) fn array_initializer(&mut self, annotation: bool) {
        self.advance();
        let mut first = true;
        loop {
            if self.eat(T::RBrace) {
                return;
            }
            if self.next().is_none() {
                self.missing("'}' expected");
                return;
            }
            if !self.array_element(annotation) {
                if self.is(T::Comma) {
                    if first && self.ahead(1) == Some(T::RBrace) {
                        self.advance_by(2);
                        return;
                    }
                    self.missing(if annotation { "Value expected" } else { "Expression expected" });
                } else if !self.is(T::RBrace) {
                    self.missing("'}' expected");
                    return;
                }
            }
            first = false;
            if !self.is(T::RBrace) {
                self.expect(T::Comma, "',' expected");
            }
        }
    }

    pub(super) fn argument_list(&mut self) {
        let goes_on = |kind: Option<T>| matches!(kind, Some(T::Ident | T::Bad | T::Comma | T::Int | T::Str));
        self.advance();
        let mut first = true;
        loop {
            let next = self.next();
            if if first { matches!(next, None | Some(T::RParen | T::RBrace | T::RBracket)) } else { !goes_on(next) } {
                break;
            }
            let mut told = false;
            if !first && !self.eat(T::Comma) {
                told = true;
                self.missing("',' or ')' expected");
            }
            first = false;
            if self.expression().is_none() {
                if !told {
                    self.missing("Expression expected");
                }
                if !goes_on(self.next()) {
                    break;
                }
                if !self.is(T::Comma) {
                    self.advance();
                }
            }
        }
        if !self.expect(T::RParen, if first { "')' expected" } else { "',' or ')' expected" }) {
            self.greedy = Some(self.at);
        }
    }

    /// Whether the `(` starts a lambda, which is parsed then.
    fn lambda_in_parens(&mut self) -> bool {
        let (first, second) = (self.ahead(1), self.ahead(2));
        let typed = match first {
            Some(T::RParen) if second == Some(T::Arrow) => false,
            Some(kind) if kind == T::At || kind.is_modifier() || kind.is_primitive() => true,
            Some(T::Ident) => match second {
                Some(T::Comma) => false,
                Some(T::RParen) if self.ahead(3) == Some(T::Arrow) => false,
                Some(T::Arrow) => return false,
                _ => {
                    let start = self.mark();
                    self.advance();
                    let found = self.type_info(ELLIPSIS | WILDCARD).is_some() && (self.is_any(&[T::Ident, T::This]) || self.is(T::RParen) && self.ahead(1) == Some(T::Arrow));
                    self.back_to(start);
                    if !found {
                        return false;
                    }
                    true
                }
            },
            _ => return false,
        };
        self.lambda(typed)
    }

    fn lambda(&mut self, typed: bool) -> bool {
        let start = self.mark();
        self.element_list(if typed { List::TypedLambda } else { List::Lambda });
        if !self.eat(T::Arrow) {
            self.back_to(start);
            return false;
        }
        if !self.code_block() && self.expression().is_none() {
            self.missing("'{' expected");
        }
        self.end_scope(start);
        self.lambda_region(start.at);
        true
    }
}
