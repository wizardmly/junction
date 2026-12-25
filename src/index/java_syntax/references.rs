//! `ReferenceParser`: types and references to classes.

use super::Parser;
use super::lexer::T;
use super::names::Declared;

/// What a type can have.
pub(super) const EAT_LAST_DOT: u8 = 0x01;
pub(super) const ELLIPSIS: u8 = 0x02;
pub(super) const WILDCARD: u8 = 0x04;
pub(super) const DIAMONDS: u8 = 0x08;
pub(super) const DISJUNCTIONS: u8 = 0x10;
pub(super) const CONJUNCTIONS: u8 = 0x20;
pub(super) const INCOMPLETE_ANNO: u8 = 0x40;
pub(super) const VAR_TYPE: u8 = 0x80;

#[derive(Default)]
pub(super) struct TypeInfo {
    pub primitive: bool,
    pub parameterized: bool,
    pub array: bool,
    pub errors: bool,
}

/// How a reference is read.
#[derive(Clone, Copy, Default)]
pub(super) struct Reference {
    pub eat_last_dot: bool,
    pub parameters: bool,
    pub import: bool,
    pub new: bool,
    pub diamonds: bool,
}

impl Parser<'_> {
    /// None when no type is there.
    pub(super) fn type_info(&mut self, flags: u8) -> Option<TypeInfo> {
        let info = self.one_type(flags, false)?;
        let operator = if flags & DISJUNCTIONS != 0 {
            T::Or
        } else if flags & CONJUNCTIONS != 0 {
            T::And
        } else {
            return Some(info);
        };
        while self.eat(operator) {
            if !self.is_any(&[T::Ident, T::At]) {
                self.missing("Identifier expected");
            }
            self.one_type(flags, false);
        }
        Some(info)
    }

    fn one_type(&mut self, flags: u8, bad_wildcard: bool) -> Option<TypeInfo> {
        self.next()?;
        if !self.deeper() {
            return None;
        }
        let info = self.type_at(flags, bad_wildcard);
        self.depth -= 1;
        info
    }

    fn type_at(&mut self, flags: u8, bad_wildcard: bool) -> Option<TypeInfo> {
        let has = |flag: u8| flags & flag != 0;
        let mut info = TypeInfo::default();
        let start = self.at;
        let annotated = self.annotations();
        if self.is_word("var") && has(VAR_TYPE) && !matches!(self.ahead(1), Some(T::Dot | T::Colon)) {
            self.remap(T::Var);
        } else if self.is(T::Var) && !has(VAR_TYPE) {
            self.remap(T::Ident);
        }
        match self.next() {
            Some(kind) if kind.is_primitive() => {
                self.advance();
                info.primitive = true;
            }
            Some(T::Quest) if has(WILDCARD) || bad_wildcard => {
                self.advance();
                if self.eat_any(&[T::Extends, T::Super]) && self.one_type(EAT_LAST_DOT, false).is_none() {
                    self.missing("Type expected");
                }
                if !has(WILDCARD) {
                    self.wrong(start..self.at, "Unexpected wildcard");
                }
                return Some(info);
            }
            Some(T::Ident) => {
                let how = Reference { eat_last_dot: has(EAT_LAST_DOT), parameters: true, diamonds: has(DIAMONDS), ..Reference::default() };
                self.reference_of(how, &mut info);
            }
            Some(T::Var) => {
                self.advance();
                return Some(info);
            }
            Some(T::Gt) if has(DIAMONDS) => {
                if annotated {
                    self.missing("Identifier expected");
                    info.errors = true;
                }
                return Some(info);
            }
            _ => {
                if annotated && has(INCOMPLETE_ANNO) {
                    self.missing("Type expected");
                    info.errors = true;
                    return Some(info);
                }
                return None;
            }
        }
        loop {
            self.annotations();
            let bracket = self.mark();
            if !self.eat(T::LBracket) {
                break;
            }
            if !self.eat(T::RBracket) {
                self.back_to(bracket);
                break;
            }
            info.array = true;
        }
        if has(ELLIPSIS) {
            self.eat(T::Ellipsis);
        }
        Some(info)
    }

    /// Whether there is a reference.
    pub(super) fn reference(&mut self, how: Reference) -> bool {
        self.reference_of(how, &mut TypeInfo::default())
    }

    pub(super) fn reference_of(&mut self, how: Reference, info: &mut TypeInfo) -> bool {
        let start = self.mark();
        self.annotations();
        let name = self.at;
        if !self.eat(T::Ident) {
            self.back_to(start);
            if how.import {
                self.missing("Identifier expected");
            }
            info.errors = true;
            return false;
        }
        if !how.import {
            self.uses_type(name);
        }
        if how.parameters {
            info.parameterized = self.type_arguments(true, how.diamonds);
        }
        while self.is(T::Dot) {
            if how.new && !how.diamonds && info.parameterized {
                return true;
            }
            let dot = self.mark();
            self.advance();
            self.annotations();
            if how.import && self.eat(T::Star) {
                return true;
            }
            if !self.eat(T::Ident) {
                if !how.eat_last_dot {
                    self.back_to(dot);
                    return true;
                }
                info.errors = true;
                self.missing(if how.import { "Identifier or '*' expected" } else { "Identifier expected" });
                return true;
            }
            if how.parameters {
                info.parameterized = self.type_arguments(true, how.diamonds);
            }
        }
        true
    }

    /// `<…>`; whether it is there and closed.
    pub(super) fn type_arguments(&mut self, wildcard: bool, diamonds: bool) -> bool {
        if !self.eat(T::Lt) {
            return false;
        }
        let mut flags = EAT_LAST_DOT | if wildcard { WILDCARD } else { 0 } | if diamonds { DIAMONDS } else { 0 };
        loop {
            if self.one_type(flags, true).is_none() {
                self.missing("Identifier expected");
            } else if let Some(bound @ (T::Extends | T::Super)) = self.next() {
                let start = self.at;
                self.reference_list(bound, T::And);
                self.wrong(start..self.at, "Unexpected bound");
            }
            if self.eat(T::Gt) {
                return true;
            }
            if !self.expect(T::Comma, "'>' or ',' expected") {
                return false;
            }
            flags &= !DIAMONDS;
        }
    }

    pub(super) fn type_parameters(&mut self) {
        if !self.eat(T::Lt) {
            return;
        }
        loop {
            if !self.type_parameter() {
                self.missing("Type parameter expected");
            }
            if !self.eat(T::Comma) {
                break;
            }
        }
        if self.eat(T::Gt) {
            return;
        }
        if self.is(T::Ident) && self.ahead(1) == Some(T::Gt) {
            self.wrong(self.at..self.at + 1, "Unexpected identifier");
            self.advance_by(2);
        } else {
            self.missing("'>' expected.");
        }
    }

    fn type_parameter(&mut self) -> bool {
        let start = self.mark();
        self.annotations();
        let wildcard = self.eat(T::Quest);
        if !wildcard && !self.eat(T::Ident) {
            self.back_to(start);
            return false;
        }
        if !wildcard {
            self.declares(self.at - 1, Declared::TypeParameter, true);
        }
        self.reference_list(T::Extends, T::And);
        if wildcard {
            self.wrong(start.at..self.at, "Unexpected wildcard");
        }
        true
    }

    /// `extends A, B`, when the next token is `start`.
    pub(super) fn reference_list(&mut self, start: T, delimiter: T) {
        if !self.eat(start) {
            return;
        }
        loop {
            if !self.reference(Reference { parameters: true, ..Reference::default() }) {
                self.missing("Identifier expected");
            }
            if !self.eat(delimiter) {
                return;
            }
        }
    }
}
