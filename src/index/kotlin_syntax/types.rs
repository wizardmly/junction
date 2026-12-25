//! Types, their parameters and arguments, and value parameters.

use super::expressions::{EXPRESSION_FIRST, EXPRESSION_FOLLOW};
use super::declarations::{Annotations, DECLARATION_FIRST, MODIFIERS, TOP_LEVEL_FIRST};
use super::colors::{MUTABLE, PROPERTY, TYPE_PARAMETER};
use super::lexer::T;
use super::names::{Note, Used};
use super::{Edge, Parser, Set, set};

const TYPE_RECOVERY: Set = TOP_LEVEL_FIRST.or(set(&[
    T::Eq, T::Comma, T::Gt, T::RBracket, T::Dot, T::RPar, T::RBrace, T::LBrace, T::Semicolon,
]));
const TYPE_FIRST: Set = set(&[T::LBracket, T::Ident, T::LPar, T::Hash, T::Dynamic]);
const TYPE_NAME_RECOVERY: Set = EXPRESSION_FIRST.or(EXPRESSION_FOLLOW).or(DECLARATION_FIRST);
pub const TYPE_PARAMETER_RECOVERY: Set = set(&[T::Where, T::LPar, T::Colon, T::LBrace, T::Gt]);
pub const PARAMETER_NAME_RECOVERY: Set = set(&[T::Colon, T::Eq, T::Comma, T::RPar, T::Val, T::Var]);
const VALUE_PARAMETER_FIRST: Set =
    set(&[T::Ident, T::LBracket, T::Val, T::Var]).or(MODIFIERS.minus(set(&[T::Fun])));
const TYPE_VALUE_PARAMETER_FIRST: Set = set(&[T::Ident, T::LBracket]).or(MODIFIERS.minus(set(&[T::Fun])));
const CONTEXT_FOLLOW: Set = set(&[T::Class, T::Object, T::Fun, T::Val, T::Var]);

/// What a list of parameters is of.
#[derive(Clone, Copy)]
enum Parameters {
    /// `(…)` of a function, or of a function type.
    Values { in_type: bool, typed: bool },
    /// `context(…)`, of a function type or a declaration.
    Context { in_type: bool },
}

impl Parser<'_> {
    pub fn type_ref(&mut self) {
        self.type_ref_or(Set::NONE);
    }

    pub fn type_ref_or(&mut self, recovery: Set) {
        self.type_contents(recovery, true);
        self.done();
    }

    /// One that a `&` doesn't go on.
    pub fn type_ref_alone(&mut self) {
        self.type_contents(Set::NONE, false);
        self.done();
    }

    /// Returns where the type's own node starts.
    fn type_contents(&mut self, recovery: Set, intersections: bool) -> usize {
        let whole = self.mark();
        if !self.deeper() {
            return whole;
        }
        self.modifiers_of(&mut None, set(&[T::Suspend]), Annotations::IN_TYPE, Set::NONE, false);
        let (next, second) = (self.ahead(1), self.ahead(2));
        let mut before_dot = true;
        let context = self.at(T::Context) && next == Some(T::LPar);
        let mut function = false;
        let start = self.mark();
        if context {
            self.context_parameters(true);
        }
        let element = self.mark();
        let qualified = next == Some(T::Dot) && second == Some(T::Ident);
        if self.at(T::Ident) && !qualified && next != Some(T::Lt) && self.at(T::Dynamic) {
            self.advance();
        } else if self.at(T::Ident) || self.at(T::Package) || self.at_parenthesized(0, "Mutable", false) {
            self.user_type();
        } else if self.at(T::LPar) {
            let parenthesized = self.mark();
            self.advance();
            let inner = self.type_contents(Set::NONE, true);
            self.drop(inner);
            if self.at(T::RPar) && self.ahead(1) != Some(T::Arrow) {
                self.advance();
                self.drop(parenthesized);
            } else {
                self.back_to(parenthesized);
                self.function_type();
                function = true;
            }
        } else {
            self.missing_or_wrong("Type expected", TYPE_RECOVERY.or(recovery));
            before_dot = false;
        }

        self.join.push(false);
        while self.at(T::Quest) && self.raw(1) != Some(T::Colon) {
            self.advance();
            self.done();
        }
        self.join.pop();

        let mut intersection = false;
        if intersections && self.at(T::And) {
            self.advance();
            self.type_ref_or(recovery);
            self.done();
            intersection = true;
        }
        if before_dot && self.at(T::Dot) && !intersection && !function {
            self.done();
            self.advance();
            if self.at(T::LPar) {
                self.function_type();
            } else {
                self.missing("Expecting function type");
            }
            function = true;
        }
        if context && !function {
            self.missing_or_wrong("Function type expected expected", TYPE_RECOVERY.or(recovery));
        }
        self.drop(element);
        self.drop(start);
        self.depth -= 1;
        whole
    }

    fn function_type(&mut self) {
        let start = self.at;
        self.value_parameters(true, true, Set::NONE);
        self.scope_ends(start);
        self.expect_or(T::Arrow, "Expecting '->' to specify return type of a function type", TYPE_FIRST);
        self.type_ref();
        self.done();
    }

    pub fn user_type(&mut self) {
        self.mark();
        if self.at(T::Package) {
            self.wrong("Expecting an element", 1);
            self.expect_or(T::Dot, "Expecting '.'", set(&[T::Ident, T::LBrace, T::RBrace]));
        }
        let mut first = true;
        loop {
            let name = self.mark();
            self.at_parenthesized(0, "Mutable", true);
            self.note(Note::Use(if first { Used::Type } else { Used::TypeMember }));
            first = false;
            if !self.expect_or(T::Ident, "Expecting type name", TYPE_NAME_RECOVERY) {
                self.drop(name);
                break;
            }
            self.done();
            self.type_arguments();
            if self.at(T::Excl) {
                self.wrong("Unexpected token", 1);
            }
            if !self.at(T::Dot) || (self.ahead(1) == Some(T::LPar) && !self.at_parenthesized(1, "Mutable", false)) {
                break;
            }
            self.done();
            self.advance();
        }
        self.done();
    }

    /// `(Mutable)List`, as platform types are written, `offset` tokens on.
    fn at_parenthesized(&mut self, offset: usize, word: &str, consume: bool) -> bool {
        // As in IntelliJ, `ahead(0)` is the next token.
        let ahead = |parser: &Self, n: usize| if n == 0 { parser.kind() } else { parser.ahead(n) };
        if ahead(self, offset) != Some(T::LPar)
            || self.ahead(offset + 1) != Some(T::Ident)
            || self.ahead(offset + 2) != Some(T::RPar)
            || self.ahead(offset + 3) != Some(T::Ident)
        {
            return false;
        }
        let mark = self.mark();
        for _ in 0..offset + 1 {
            self.advance();
        }
        let found = self.word() == word;
        if found && consume {
            self.advance();
            self.advance();
            self.wrong_from(mark, "Unexpected tokens");
        } else {
            self.back_to(mark);
        }
        found
    }

    pub fn type_arguments(&mut self) {
        if self.at(T::Lt) {
            self.mark();
            self.try_type_arguments(Set::NONE);
            self.done();
        }
    }

    /// Whether they are closed with a `>`.
    pub fn try_type_arguments(&mut self, recovery: Set) -> bool {
        self.in_newlines(false, |p| {
            p.advance();
            loop {
                p.mark();
                p.at_parenthesized(0, "out", true);
                let not_before = set(&[T::Comma, T::Colon, T::Gt]);
                p.modifiers_of(&mut None, set(&[T::In, T::Out]), Annotations::NONE, not_before, false);
                if !p.eat(T::Mul) {
                    p.type_ref_or(recovery);
                }
                p.done();
                if !p.eat(T::Comma) || p.at(T::Gt) {
                    break;
                }
            }
            p.expect(T::Gt, "Expecting a '>'")
        })
    }

    pub fn type_parameters(&mut self, recovery: Set) -> bool {
        if !self.at(T::Lt) {
            return false;
        }
        self.mark();
        self.in_newlines(false, |p| {
            p.advance();
            loop {
                if p.at(T::Comma) {
                    p.wrong("Expecting type parameter declaration", 1);
                }
                p.type_parameter();
                if !p.eat(T::Comma) || p.at(T::Gt) {
                    break;
                }
            }
            p.expect_or(T::Gt, "Missing '>'", recovery);
        });
        self.done();
        true
    }

    fn type_parameter(&mut self) {
        if self.at_set(TYPE_PARAMETER_RECOVERY) {
            return self.missing("Type parameter declaration expected");
        }
        self.mark();
        self.modifiers(set(&[T::Gt, T::Comma, T::Colon]));
        self.style_name(TYPE_PARAMETER);
        self.note(Note::TypeParameter);
        self.expect_or(T::Ident, "Type parameter name expected", Set::NONE);
        if self.eat(T::Colon) {
            self.type_ref();
        }
        self.done();
    }

    /// `where T : …`, which needs type parameters.
    pub fn type_constraints_of(&mut self, parameters: bool) {
        let mark = self.mark();
        let constraints = self.type_constraints();
        self.wrong_if(
            mark,
            constraints && !parameters,
            "Type constraints are not allowed when no type parameters declared",
        );
    }

    pub fn type_constraints(&mut self) -> bool {
        if !self.eat(T::Where) {
            return false;
        }
        self.mark();
        loop {
            if self.at(T::Comma) {
                self.wrong("Type constraint expected", 1);
            }
            self.type_constraint();
            if !self.eat(T::Comma) {
                break;
            }
        }
        self.done();
        true
    }

    fn type_constraint(&mut self) {
        self.mark();
        self.annotations(Annotations::DEFAULT);
        let name = self.mark();
        let recovery = TYPE_FIRST.or(set(&[T::LBrace, T::RBrace]));
        self.note(Note::Use(Used::Type));
        let named =
            self.expect_or(T::Ident, "Expecting type parameter name", recovery.or(set(&[T::Colon, T::Comma])));
        self.done_if(name, named);
        self.expect_or(T::Colon, "Expecting ':' before the upper bound", recovery);
        self.type_ref();
        self.done();
    }

    pub fn value_parameters(&mut self, in_type: bool, typed: bool, recovery: Set) {
        self.mark();
        self.in_newlines(false, |p| p.parameters(Parameters::Values { in_type, typed }, in_type, recovery));
        self.done();
    }

    /// `context(…)`; whether it can only be that.
    pub fn context_parameters(&mut self, in_type: bool) -> bool {
        self.mark();
        self.advance();
        let right = if self.ahead(1) == Some(T::RPar) {
            self.advance();
            self.missing("Empty context parameter list");
            self.advance();
            false
        } else {
            self.parameters(Parameters::Context { in_type }, in_type, CONTEXT_FOLLOW)
        };
        self.done();
        right
    }

    fn parameters(&mut self, of: Parameters, in_type: bool, recovery: Set) -> bool {
        self.advance();
        let mut right = true;
        if !self.at(T::RPar) && !self.at_set(recovery) {
            loop {
                let before = self.at;
                if self.at(T::RPar) {
                    break;
                }
                right &= self.parameter_of(of);
                if self.eat(T::Comma) {
                    continue;
                }
                if self.at(T::Colon) {
                    if self.gave_up {
                        break;
                    }
                    continue;
                }
                if !self.at(T::RPar) {
                    self.missing("Expecting comma or ')'");
                    right = false;
                }
                let first = if in_type { TYPE_VALUE_PARAMETER_FIRST } else { VALUE_PARAMETER_FIRST };
                if !self.at_set(first) || before == self.at {
                    break;
                }
            }
        }
        self.expect_or(T::RPar, "Expecting ')'", recovery) && right
    }

    fn parameter_of(&mut self, of: Parameters) -> bool {
        match of {
            Parameters::Values { in_type: false, typed } => {
                self.value_parameter(typed);
                true
            }
            Parameters::Values { in_type: true, typed } => {
                if !self.value_parameter_or_back(true, typed) {
                    let mark = self.mark();
                    let not_before = set(&[T::Comma, T::Colon, T::Eq, T::RPar]);
                    self.modifiers_of(&mut None, set(&[T::Out, T::Vararg]), Annotations::NONE, not_before, false);
                    self.type_ref();
                    self.declared(mark, Edge::DocComment);
                }
                true
            }
            Parameters::Context { in_type } => {
                if self.value_parameter_or_back(true, true) {
                    return true;
                }
                self.mark();
                if !in_type && self.at_label() {
                    self.label_definition();
                }
                self.type_ref();
                self.done();
                in_type
            }
        }
    }

    pub fn value_parameter(&mut self, typed: bool) {
        self.value_parameter_or_back(false, typed);
    }

    /// With `back`, nothing of it is left when it isn't one.
    fn value_parameter_or_back(&mut self, back: bool, typed: bool) -> bool {
        let mark = self.mark();
        self.modifiers(set(&[T::Comma, T::Colon, T::Eq, T::RPar]));
        let property = self.at(T::Var) || self.at(T::Val);
        if property {
            let mutable = self.kind() == Some(T::Var);
            self.advance();
            if self.at(T::Ident) && self.ahead(1) != Some(T::Lt) {
                self.style(1, PROPERTY);
                if mutable {
                    self.style(1, MUTABLE);
                }
            }
        }
        if !back && self.ahead(1) != Some(T::Lt) {
            self.note(if property { Note::Property } else { Note::Parameter });
        }
        if !self.value_parameter_rest(typed) && back {
            self.back_to(mark);
            return false;
        }
        self.declared(mark, Edge::DocComment);
        true
    }

    fn value_parameter_rest(&mut self, typed: bool) -> bool {
        let mut right = true;
        if self.at(T::Comma) || self.at(T::RPar) {
            self.missing("Expecting a parameter declaration");
            right = false;
        } else if self.at(T::Ident) && self.ahead(1) == Some(T::Lt) {
            self.missing("Parameter name expected");
            right = false;
            self.type_ref();
        } else if self.at(T::Colon) {
            self.missing("Parameter name expected");
            self.advance();
            self.type_ref();
        } else {
            self.expect_or(T::Ident, "Parameter name expected", PARAMETER_NAME_RECOVERY);
            if self.eat(T::Colon) {
                if self.at(T::Ident) && self.ahead(1) == Some(T::Colon) {
                    self.missing("Type reference expected");
                    return false;
                }
                self.type_ref();
            } else if typed {
                self.missing_or_wrong("Parameters must have type annotation", PARAMETER_NAME_RECOVERY);
                right = false;
            }
        }
        if self.eat(T::Eq) {
            self.expression();
        }
        right
    }
}
