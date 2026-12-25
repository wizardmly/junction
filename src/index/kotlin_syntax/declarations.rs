//! Files, classes, functions, properties, modifiers and annotations.

use super::colors::{ANNOTATION, FUNCTION, MUTABLE, PROPERTY, STATIC, Style};
use super::lexer::T;
use super::types::{PARAMETER_NAME_RECOVERY, TYPE_PARAMETER_RECOVERY};
use super::names::Note;
use super::{CodeKind, Edge, Item, Parser, Set, What, set};

pub const TOP_LEVEL_FIRST: Set =
    set(&[T::TypeAlias, T::Interface, T::Class, T::Object, T::Fun, T::Val, T::Var, T::Package]);
pub const DECLARATION_FIRST: Set = TOP_LEVEL_FIRST.or(set(&[T::Init, T::Get, T::Set, T::Constructor]));
pub const MODIFIERS: Set = set(&[
    T::Public, T::Protected, T::Private, T::Internal, T::Expect, T::Actual, T::Final, T::Open, T::Abstract,
    T::Sealed, T::Const, T::External, T::Override, T::LateInit, T::TailRec, T::Vararg, T::Suspend, T::Inner, T::Enum,
    T::Annotation, T::Fun, T::Companion, T::Inline, T::Value, T::Infix, T::Operator, T::Data, T::Out, T::In,
    T::Reified, T::NoInline, T::CrossInline,
]);
const ANNOTATION_TARGETS: Set = set(&[
    T::All, T::File, T::Field, T::Get, T::Set, T::Property, T::Receiver, T::Param, T::SetParam, T::Delegate,
]);
const BRACES: Set = set(&[T::LBrace, T::RBrace]);
pub const VALUE_ARGUMENTS_RECOVERY: Set = set(&[T::LBrace, T::Semicolon, T::RPar, T::LineEnd, T::RBrace]);
const PROPERTY_NAME_FOLLOW: Set =
    set(&[T::Colon, T::Eq, T::LBrace, T::RBrace, T::Semicolon, T::Val, T::Var, T::Fun, T::Class]);
const ACCESSOR_FIRST_OR_END: Set =
    MODIFIERS.or(set(&[T::At, T::Get, T::Set, T::Field, T::LineEnd, T::RBrace]));
const FUNCTION_NAME_FOLLOW: Set = set(&[T::Lt, T::LPar, T::RPar, T::Colon, T::Eq]);
const VALUE_PARAMETERS_FOLLOW: Set = set(&[T::Eq, T::LBrace, T::RBrace, T::Semicolon, T::RPar]);
/// A receiver type doesn't go on after these.
const AFTER_RECEIVER: Set = TOP_LEVEL_FIRST.or(set(&[T::Eq, T::Colon, T::LBrace, T::RBrace, T::By]));

/// Which annotations can be where modifiers are.
#[derive(Clone, Copy)]
pub struct Annotations {
    allowed: bool,
    /// Of the file: `@file:…`.
    file: bool,
    /// Without a `package` after them.
    package_omitted: bool,
    context: bool,
    in_type: bool,
    /// `@A (…)` isn't an annotation with arguments.
    space_counts: bool,
}

impl Annotations {
    pub const NONE: Annotations = Annotations {
        allowed: false, file: false, package_omitted: false, context: false, in_type: false, space_counts: false,
    };
    pub const DEFAULT: Annotations = Annotations { allowed: true, context: true, ..Self::NONE };
    pub const IN_TYPE: Annotations = Annotations { allowed: true, in_type: true, ..Self::NONE };
    const FILE: Annotations = Annotations { allowed: true, file: true, ..Self::NONE };
    const FILE_WITHOUT_PACKAGE: Annotations = Annotations { package_omitted: true, ..Self::FILE };
}

/// The modifiers that change how what is after them is read.
#[derive(Default)]
pub struct Modifiers {
    enum_: bool,
    companion: bool,
    annotation: bool,
}

/// Where a declaration is.
#[derive(Clone, Copy, PartialEq)]
pub enum Place {
    /// In a file or a class.
    Member,
    Local,
    /// In a script, outside of everything.
    Script,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Declared {
    Property,
    Other,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Name {
    Required,
    Allowed,
    Prohibited,
}

/// How the names in a `(a, b)` that is taken apart are written.
#[derive(Clone, Copy, PartialEq)]
pub enum Destructuring {
    /// `a`, after a `var` with `mutable`.
    Short { mutable: bool },
    /// `val a`.
    Full,
    /// The same without `var`.
    ValOnly,
}

impl Parser<'_> {
    pub fn file(&mut self) {
        self.mark();
        self.preamble();
        while !self.eof() {
            self.top_level_declaration();
        }
        if !self.gave_up && matches!(self.raw(-1), Some(T::BlockComment | T::DocComment)) {
            let token = &self.tokens[self.at - 1];
            if token.end - token.start < 3 || !self.text[..token.end].ends_with("*/") {
                self.wrong("Unclosed comment", 0);
                // After the comment.
                if let [.., start, _] = &mut self.items[..] {
                    start.edge = Edge::None;
                }
            }
        }
        self.done();
    }

    pub fn script(&mut self) {
        self.mark();
        self.preamble();
        self.mark();
        self.mark();
        self.statements(true);
        while !self.eof() {
            self.wrong("Unexpected symbol", 1);
        }
        self.done();
    }

    fn preamble(&mut self) {
        let first = self.mark();
        self.file_annotations(Annotations::FILE);
        self.mark();
        self.modifiers(Set::NONE);
        if self.eat(T::Package) {
            self.package_name();
            self.drop(first);
            self.eat(T::Semicolon);
            self.done();
        } else {
            self.back_to(first);
            self.file_annotations(Annotations::FILE_WITHOUT_PACKAGE);
        }
        self.imports();
    }

    fn package_name(&mut self) {
        const RECOVERY: Set = set(&[T::Dot, T::LineEnd]);
        const NAMES: &str = "Package name must be a '.'-separated identifier list";
        let mut name = self.mark();
        // Whether the node of the first name is there already.
        let (mut simple, mut made) = (true, false);
        loop {
            if self.newline() {
                self.missing_or_wrong(
                    "Package name must be a '.'-separated identifier list placed on a single line",
                    RECOVERY,
                );
                break;
            }
            if self.eat(T::Dot) {
                self.wrong_from(name, NAMES);
                (name, made) = (self.mark(), false);
                continue;
            }
            let part = self.mark();
            let found = self.expect_or(T::Ident, NAMES, RECOVERY);
            self.done_if(part, found);
            if !simple {
                self.done();
                made = true;
            }
            if !self.eat(T::Dot) {
                break;
            }
            if simple && !found {
                self.drop(name);
                (name, made) = (self.mark(), false);
            } else {
                simple = false;
            }
        }
        if !made {
            self.drop(name);
        }
    }

    fn imports(&mut self) {
        if !self.at(T::Import) {
            return;
        }
        self.mark();
        while self.at(T::Import) {
            self.import();
        }
        self.done();
    }

    fn import(&mut self) {
        let import = self.mark();
        self.advance();
        if self.import_ends("Expecting qualified name") {
            return;
        }
        if !self.at(T::Ident) {
            self.wrong_until("Expecting qualified name", set(&[T::LineEnd]));
            self.done();
            self.eat(T::Semicolon);
            return;
        }
        self.note(Note::Import);
        self.advance();
        while self.at(T::Dot) && self.ahead(1) != Some(T::Mul) {
            self.advance();
            if self.import_ends("Import must be placed on a single line") {
                return;
            }
            self.note(Note::Import);
            let name = self.mark();
            let recovery = set(&[T::As, T::Dot, T::LineEnd]);
            let found =
                self.expect_or(T::Ident, "Qualified name must be a '.'-separated identifier list", recovery);
            self.done_if(name, found);
        }
        if self.eat(T::Dot) {
            self.advance();
            if self.at(T::As) {
                let alias = self.mark();
                self.advance();
                if self.import_ends("Expecting identifier") {
                    return self.drop(alias);
                }
                self.eat(T::Ident);
                self.done();
                self.wrong_from(alias, "Cannot rename all imported items to one identifier");
            }
        }
        if self.at(T::As) {
            self.mark();
            self.advance();
            if self.newline() {
                self.done();
            }
            if self.import_ends("Expecting identifier") {
                return;
            }
            self.expect_or(T::Ident, "Expecting identifier", set(&[T::Semicolon]));
            self.done();
        }
        self.eat(T::Semicolon);
        self.declared(import, Edge::None);
    }

    fn import_ends(&mut self, message: &'static str) -> bool {
        let ends = self.newline();
        if ends {
            self.missing(message);
            self.done();
        }
        ends
    }

    fn top_level_declaration(&mut self) {
        if self.eat(T::Semicolon) {
            return;
        }
        let mark = self.mark();
        let mut modifiers = Modifiers::default();
        self.modifiers_of(&mut Some(&mut modifiers), MODIFIERS, Annotations::DEFAULT, Set::NONE, false);
        if self.declaration(&modifiers, Name::Required, Place::Member).is_some() {
            return self.declared(mark, Edge::Comments);
        }
        if self.at(T::LBrace) {
            self.missing("Expecting a top level declaration");
            self.block();
            return self.declared(mark, Edge::Comments);
        }
        if self.at(T::Import) {
            self.missing("imports are only allowed in the beginning of file");
            self.imports();
        } else {
            self.wrong("Expecting a top level declaration", 1);
        }
        self.drop(mark);
    }

    pub fn declaration(&mut self, modifiers: &Modifiers, object_name: Name, place: Place) -> Option<Declared> {
        match self.kind()? {
            kind @ (T::Class | T::Interface) => {
                let color = (modifiers.annotation && kind == T::Class).then_some(ANNOTATION);
                self.class_or_object(false, Name::Required, true, modifiers.enum_, true, color);
            }
            T::Fun => {
                let start = self.at;
                self.function(false);
                if place == Place::Local {
                    self.push(What::Note(Note::LocalFunction(start)));
                }
            }
            T::Val | T::Var => return Some(self.property(place)),
            T::LPar | T::LBracket => {
                return matches!(self.ahead(1), Some(T::Val | T::Var)).then(|| self.property(place));
            }
            T::TypeAlias => self.type_alias(),
            T::Object => self.class_or_object(true, object_name, true, false, true, None),
            T::Ident if modifiers.enum_ && place == Place::Member => {
                self.class_or_object(false, Name::Required, true, true, false, None);
            }
            _ => return None,
        }
        Some(Declared::Other)
    }

    /// Modifiers and annotations.
    pub fn modifiers(&mut self, not_before: Set) -> bool {
        self.modifiers_of(&mut None, MODIFIERS, Annotations::DEFAULT, not_before, false)
    }

    /// A word of `keywords` isn't a modifier before one of `not_before`.
    pub fn modifiers_of(
        &mut self, found: &mut Option<&mut Modifiers>, keywords: Set, annotations: Annotations, not_before: Set,
        local: bool,
    ) -> bool {
        let list = self.mark();
        let any = self.modifier_list(found, keywords, annotations, not_before, local);
        self.done_if(list, any);
        any
    }

    fn modifier_list(
        &mut self, found: &mut Option<&mut Modifiers>, keywords: Set, annotations: Annotations, not_before: Set,
        local: bool,
    ) -> bool {
        let mut any = false;
        while !self.eof() {
            if self.at(T::At) && annotations.allowed {
                let before = self.mark();
                if !self.annotation_or_list(annotations) && !annotations.space_counts {
                    self.back_to(before);
                    let annotations = Annotations { space_counts: true, in_type: true, ..annotations };
                    self.modifier_list(found, keywords, annotations, not_before, local);
                    return true;
                }
                self.drop(before);
            } else if self.at(T::Context) && annotations.context && self.ahead(1) == Some(T::LPar) {
                let before = self.mark();
                if !self.context_parameters(false) && local {
                    self.back_to(before);
                    break;
                }
                self.drop(before);
            } else if !self.modifier(found, keywords, not_before) {
                break;
            }
            any = true;
        }
        any
    }

    fn modifier(&mut self, found: &mut Option<&mut Modifiers>, keywords: Set, not_before: Set) -> bool {
        if !self.at_set(keywords) {
            return false;
        }
        let next = self.ahead(1);
        if (self.at(T::Fun) && next != Some(T::Interface)) || next.is_none_or(|next| not_before.has(next)) {
            return false;
        }
        if let Some(found) = found {
            found.enum_ |= self.kind() == Some(T::Enum);
            found.companion |= self.kind() == Some(T::Companion);
            found.annotation |= self.kind() == Some(T::Annotation);
        }
        self.advance();
        self.done();
        true
    }

    fn file_annotations(&mut self, of: Annotations) {
        let list = self.mark();
        let any = self.annotations(of);
        self.done_if(list, any);
    }

    pub fn annotations(&mut self, of: Annotations) -> bool {
        let any = self.annotation_or_list(of);
        while any && self.annotation_or_list(of) {}
        any
    }

    fn annotation_or_list(&mut self, of: Annotations) -> bool {
        const MESSAGE: &str = "Expected annotation identifier after ':'";
        if !self.at(T::At) {
            return false;
        }
        let next = self.raw(1);
        let target = next.is_some_and(|next| next == T::Ident || ANNOTATION_TARGETS.has(next));
        let (what, colon) = if target && self.ahead(2) == Some(T::Colon) {
            (self.ahead(3), Some(3))
        } else if self.ahead(1) == Some(T::Colon) {
            (self.ahead(2), Some(2))
        } else {
            (next, None)
        };
        match (what, colon) {
            (Some(T::Ident), _) => return self.annotation(of),
            (Some(T::LBracket), _) => return self.annotation_list(of),
            (_, Some(_)) => {
                let tokens = if self.ahead(1) == Some(T::Colon) { 2 } else { 3 };
                self.wrong(MESSAGE, tokens);
            }
            _ => self.wrong("Expected annotation identifier after '@'", 1),
        }
        true
    }

    /// `@[A B]`.
    fn annotation_list(&mut self, of: Annotations) -> bool {
        let mark = self.mark();
        self.in_newlines(false, |p| {
            p.advance();
            if !p.annotation_target_if_any(of) {
                p.back_to(mark);
                return false;
            }
            p.advance();
            if !p.at(T::Ident) && !p.at(T::At) {
                p.missing("Expecting a list of annotations");
            } else {
                while p.at(T::Ident) || p.at(T::At) {
                    if p.at(T::At) {
                        p.wrong("No '@' needed in annotation list", 1);
                        continue;
                    }
                    p.annotation(Annotations::DEFAULT);
                    while p.at(T::Comma) {
                        p.wrong("No commas needed to separate annotations", 1);
                    }
                }
            }
            p.expect(T::RBracket, "Expecting ']' to close the annotation list");
            p.done();
            true
        })
    }

    fn annotation_target_if_any(&mut self, of: Annotations) -> bool {
        const MESSAGE: &str = "Expected annotation target before ':'";
        if self.at(T::Colon) {
            self.wrong(MESSAGE, 1);
            return true;
        }
        let target = if self.at_set(ANNOTATION_TARGETS) { self.kind() } else { None };
        let colon = self.ahead(1) == Some(T::Colon);
        if of.package_omitted && !(target == Some(T::File) && colon) {
            return false;
        }
        if colon && target.is_none() && self.at(T::Ident) {
            self.wrong(MESSAGE, 1);
            self.advance();
            return true;
        }
        if let Some(target) = target.or(of.file.then_some(T::File)) {
            self.annotation_target(target);
        }
        true
    }

    fn annotation_target(&mut self, target: T) {
        macro_rules! message {
            ($word:literal) => {
                concat!("Expecting \"", $word, ":\" prefix for ", $word, " annotations")
            };
        }
        let message = match target {
            T::All => message!("all"),
            T::Field => message!("field"),
            T::Get => message!("get"),
            T::Set => message!("set"),
            T::Property => message!("property"),
            T::Receiver => message!("receiver"),
            T::Param => message!("param"),
            T::SetParam => message!("setparam"),
            T::Delegate => message!("delegate"),
            _ => message!("file"),
        };
        let mark = self.mark();
        let found = self.expect(target, message);
        self.done_if(mark, found);
        if !self.eat(T::Colon) {
            self.missing_or_wrong(message, set(&[T::Ident, T::RBracket, T::LBracket]));
        }
    }

    fn annotation(&mut self, of: Annotations) -> bool {
        let (mark, start) = (self.mark(), self.at);
        let sign = self.eat(T::At);
        if sign && !self.annotation_target_if_any(of) {
            self.back_to(mark);
            return false;
        }
        self.mark();
        self.user_type();
        if sign {
            self.style_from(start, ANNOTATION);
        }
        self.done();
        self.type_arguments();
        if self.at(T::LPar)
            && !matches!(self.ahead(1), Some(T::Val | T::Var))
            && !(of.space_counts && self.raw(-1).is_some_and(T::is_blank))
        {
            self.value_arguments_of(true);
            // `@A () -> Unit`: they were the function type's.
            if of.in_type && (self.last() != Some(T::RPar) || self.at(T::Arrow)) {
                self.done();
                return false;
            }
        }
        self.done();
        true
    }

    /// From `class`, `interface` or `object` on; without one after `enum`
    /// when `keyword` is false.
    fn class_or_object(
        &mut self, object: bool, name: Name, optional_body: bool, enum_: bool, keyword: bool, color: Option<Style>,
    ) {
        if !self.deeper() {
            return;
        }
        let start = self.at;
        self.class_or_object_deep(object, name, optional_body, enum_, keyword, color);
        self.push(What::Note(Note::Class(start)));
        self.depth -= 1;
    }

    fn class_or_object_deep(
        &mut self, object: bool, name: Name, optional_body: bool, enum_: bool, keyword: bool, color: Option<Style>,
    ) {
        let start = self.at;
        if keyword {
            self.advance();
        } else {
            self.missing("'class' keyword is expected after 'enum'");
        }
        if name == Name::Required {
            let recovery = TOP_LEVEL_FIRST.or(set(&[T::Lt, T::LPar, T::Colon, T::LBrace]));
            if let Some(color) = color {
                self.style_name(color);
            }
            self.expect_or(T::Ident, "Name expected", recovery);
        } else if self.at(T::Ident) {
            if name == Name::Prohibited {
                self.wrong("An object expression cannot bind a name", 1);
            } else {
                self.advance();
            }
        }
        let parameters = self.type_parameters(TYPE_PARAMETER_RECOVERY);

        let before = self.mark();
        let constructor = self.mark();
        let modifiers = self.modifiers(Set::NONE);
        // Those are the next declaration's.
        if modifiers && !self.at_set(set(&[T::LPar, T::LBrace, T::Colon, T::Constructor])) {
            return self.back_to(before);
        }
        self.drop(before);
        let keyword = self.eat(T::Constructor);
        if self.at(T::LPar) {
            self.value_parameters(false, true, BRACES);
            self.done();
        } else if modifiers || keyword {
            self.done();
            self.missing(if keyword {
                "Expecting primary constructor parameter list"
            } else {
                "Expecting 'constructor' keyword"
            });
        } else {
            self.drop(constructor);
        }

        if self.eat(T::Colon) {
            self.supertypes();
        }
        self.push(What::Note(Note::ClassHeader(start)));
        let (mark, at) = (self.mark(), self.at);
        self.type_constraints_of(parameters);
        self.wrong_if(mark, object && self.at != at, "Where clause is not allowed for objects");
        if self.at(T::LBrace) {
            if enum_ { self.enum_body() } else { self.class_body() }
        } else if !optional_body {
            self.mark();
            self.missing("Expecting a class body");
            self.done();
        }
    }

    pub fn object(&mut self) {
        self.class_or_object(true, Name::Prohibited, false, false, true, None);
    }

    fn enum_body(&mut self) {
        self.mark();
        self.in_newlines(true, |p| {
            p.advance();
            if !p.enum_entries() && !p.at(T::RBrace) {
                p.missing("Expecting ';' after the last enum entry or '}' to close enum class body");
            }
            p.members();
            p.expect(T::RBrace, "Expecting '}' to close enum class body");
        });
        self.done();
    }

    /// Whether members can come after them.
    fn enum_entries(&mut self) -> bool {
        while !self.eof() && !self.at(T::RBrace) {
            let entry = self.mark();
            self.modifiers(set(&[T::Comma, T::Semicolon, T::RBrace]));
            if self.at_set(set(&[T::Constructor, T::Init])) || !self.at(T::Ident) {
                self.back_to(entry);
                // There may be none before the `;`.
                return self.eat(T::Semicolon);
            }
            self.style(1, STATIC);
            self.advance();
            if self.at(T::LPar) {
                self.mark();
                self.done();
                self.value_arguments();
            }
            if self.at(T::LBrace) {
                self.class_body();
            }
            let comma = self.eat(T::Comma);
            let semicolon = self.eat(T::Semicolon);
            self.declared(entry, Edge::Comments);
            if semicolon || !comma {
                return semicolon;
            }
        }
        false
    }

    fn class_body(&mut self) {
        self.mark();
        self.in_newlines(true, |p| {
            if p.expect(T::LBrace, "Expecting a class body") {
                p.members();
                p.expect(T::RBrace, "Missing '}");
            }
        });
        self.done();
    }

    fn members(&mut self) {
        let outside = std::mem::replace(&mut self.inside.class, true);
        while !self.eof() && !self.at(T::RBrace) {
            self.member();
        }
        self.inside.class = outside;
    }

    fn member(&mut self) {
        if self.eat(T::Semicolon) {
            return;
        }
        let mark = self.mark();
        let companion_block = self.at(T::Companion) && self.ahead(1) == Some(T::LBrace);
        let mut modifiers = Modifiers::default();
        self.modifiers_of(&mut Some(&mut modifiers), MODIFIERS, Annotations::DEFAULT, Set::NONE, false);
        if companion_block {
            self.class_body();
        } else if !self.member_rest(&modifiers) {
            self.missing_or_wrong("Expecting member declaration", Set::NONE);
            return self.drop(mark);
        }
        self.declared(mark, Edge::Comments);
    }

    fn member_rest(&mut self, modifiers: &Modifiers) -> bool {
        let object_name = if modifiers.companion { Name::Allowed } else { Name::Required };
        if self.declaration(modifiers, object_name, Place::Member).is_some() {
            return true;
        }
        if self.eat(T::Init) {
            if self.at(T::LBrace) {
                self.block();
            } else {
                self.wrong("Expecting '{' after 'init'", 0);
            }
        } else if self.at(T::Constructor) {
            let start = self.at;
            self.secondary_constructor();
            self.push(What::Note(Note::Function(start)));
        } else if self.at(T::LBrace) {
            self.missing("Expecting member declaration");
            self.block();
        } else {
            return false;
        }
        true
    }

    fn secondary_constructor(&mut self) {
        self.advance();
        if self.at(T::LPar) {
            self.value_parameters(false, true, VALUE_ARGUMENTS_RECOVERY);
        } else {
            self.missing_or_wrong("Expecting '('", VALUE_ARGUMENTS_RECOVERY.or(set(&[T::Colon])));
        }
        if self.eat(T::Colon) {
            let call = self.mark();
            if self.at(T::This) || self.at(T::Super) {
                self.advance();
                self.done();
                self.value_arguments();
            } else {
                self.missing("Expecting a 'this' or 'super' constructor call");
                let mut wrong = None;
                if !self.at(T::LPar) {
                    wrong = Some(self.mark());
                    self.advance();
                }
                self.value_arguments();
                if let Some(wrong) = wrong {
                    if self.at(T::LBrace) { self.drop(wrong) } else { self.back_to(wrong) }
                }
            }
            self.done_left_bound(call);
        } else {
            let call = self.mark();
            self.done_left_bound(call);
        }
        if self.at(T::LBrace) {
            self.block();
        }
    }

    fn type_alias(&mut self) {
        let start = self.at;
        self.advance();
        let recovery = TOP_LEVEL_FIRST.or(set(&[T::Lt, T::Eq, T::Semicolon]));
        self.expect_or(T::Ident, "Type name expected", recovery);
        self.type_parameters(TYPE_PARAMETER_RECOVERY);
        if self.at(T::Where) {
            let mark = self.mark();
            self.type_constraints();
            self.wrong_from(mark, "Type alias parameters can't have bounds");
        }
        self.expect_or(T::Eq, "Expecting '='", TOP_LEVEL_FIRST.or(set(&[T::Semicolon])));
        self.type_ref();
        self.scope_ends(start);
        self.eat(T::Semicolon);
    }

    pub fn property(&mut self, place: Place) -> Declared {
        let short = self.at(T::Val) || self.at(T::Var);
        let (mutable, start) = (self.kind() == Some(T::Var), self.at);
        if short {
            self.advance();
        }
        let parameters =
            self.at(T::Lt) && self.type_parameters(set(&[T::Ident, T::Eq, T::Colon, T::Semicolon]));
        self.join.push(false);
        let mark = self.mark();
        let receiver =
            self.receiver_type("Expecting '.' before a property name", PROPERTY_NAME_FOLLOW);
        let several = self.at(T::LPar) || self.at(T::LBracket);
        self.wrong_if(mark, several && receiver, "Receiver type is not allowed on a destructuring declaration");

        let on_next_line = self.newline() || self.eof();
        let before_name = self.mark();
        if several {
            let mark = self.mark();
            let follow =
                if short { PROPERTY_NAME_FOLLOW } else { PROPERTY_NAME_FOLLOW.minus(set(&[T::Val, T::Var])) };
            let names = if short { Destructuring::Short { mutable } } else { Destructuring::Full };
            self.destructuring(follow, PROPERTY_NAME_FOLLOW.or(PARAMETER_NAME_RECOVERY), names);
            self.wrong_if(
                mark,
                place == Place::Member,
                "Destructuring declarations are only allowed for local variables/values",
            );
        } else if self.at(T::Ident) {
            if receiver || (place != Place::Local && !self.inside.class) {
                self.style(1, STATIC);
            } else if place != Place::Local {
                self.style(1, PROPERTY);
            }
            if mutable {
                self.style(1, MUTABLE);
            }
            if place == Place::Local {
                self.note(Note::Local { mutable });
            }
            self.advance();
        } else if !self.eat_or_backtick(T::Ident) {
            self.missing_or_wrong(
                if receiver { "Expecting property name" } else { "Expecting property name or receiver type" },
                PROPERTY_NAME_FOLLOW.or(BRACES).or(TOP_LEVEL_FIRST),
            );
        }
        self.join.pop();

        let typed = self.at(T::Colon);
        if typed {
            let mark = self.mark();
            self.advance();
            self.type_ref();
            self.wrong_if(mark, several, "Type annotations are not allowed on destructuring declarations");
        }
        self.type_constraints_of(parameters);
        let valued = self.at(T::By) || self.at(T::Eq);
        if valued {
            self.advance();
            self.expression();
        } else if on_next_line && !typed && !receiver {
            // The name there is what comes next.
            if !several || short {
                self.back_to(before_name);
                self.missing("Expecting property name or receiver type");
            } else {
                self.drop(before_name);
            }
            return Declared::Property;
        }
        self.drop(before_name);
        if place == Place::Local {
            self.push(What::Note(Note::LocalsFrom(start)));
        } else {
            self.accessors(mutable);
            self.scope_ends(start);
        }
        Declared::Property
    }

    fn accessors(&mut self, mutable: bool) {
        let outside = std::mem::replace(&mut self.inside.mutable, mutable);
        self.accessors_rest();
        self.inside.mutable = outside;
    }

    fn accessors_rest(&mut self) {
        let ends = self.in_newlines(true, |p| p.eat(T::Semicolon) && p.newline());
        if ends {
            return;
        }
        let mut found = Set::NONE;
        while let Some(kind) = self.accessor(found) {
            found = found.or(set(&[kind]));
        }
        if self.at_set(set(&[T::LineEnd, T::RBrace])) {
            self.eat(T::Semicolon);
        } else if self.last() != Some(T::Semicolon) {
            self.wrong_until(
                "Property getter or setter expected",
                DECLARATION_FIRST.or(set(&[T::LineEnd, T::LBrace, T::RBrace])),
            );
        }
    }

    /// `get`, `set` or `field`, unless there was one before.
    fn accessor(&mut self, before: Set) -> Option<T> {
        let (mark, start) = (self.mark(), self.at);
        self.modifiers(Set::NONE);
        let kind = [T::Get, T::Set, T::Field].into_iter().find(|kind| self.at(*kind));
        let Some(kind) = kind.filter(|kind| !before.has(*kind)) else {
            self.back_to(mark);
            return None;
        };
        self.advance();
        if !self.at(T::LPar) && kind != T::Field {
            if self.at_set(ACCESSOR_FIRST_OR_END) {
                self.declared(mark, Edge::Comments);
                return Some(kind);
            }
            self.wrong_until("Accessor body expected", ACCESSOR_FIRST_OR_END.or(set(&[T::LBrace, T::LPar, T::Eq])));
        }
        if kind != T::Field {
            self.in_newlines(false, |p| p.accessor_parameters(kind == T::Set));
        }
        if self.eat(T::Colon) {
            self.type_ref();
        }
        if kind != T::Field {
            self.contract();
            let outside = std::mem::replace(&mut self.inside.accessor, true);
            self.function_body();
            self.inside.accessor = outside;
        } else if self.eat(T::Eq) {
            self.expression();
            self.eat(T::Semicolon);
        }
        self.push(What::Note(Note::Function(start)));
        self.declared(mark, Edge::Comments);
        Some(kind)
    }

    fn accessor_parameters(&mut self, setter: bool) {
        self.mark();
        self.expect_or(T::LPar, "Expecting '('", set(&[T::RPar, T::Ident, T::Colon, T::LBrace, T::Eq]));
        if setter {
            self.mark();
            self.modifiers(set(&[T::Comma, T::Colon, T::RPar]));
            self.note(Note::Parameter);
            self.expect_or(T::Ident, "Expecting parameter name", set(&[T::RPar, T::Colon, T::LBrace, T::Eq]));
            if self.eat(T::Colon) {
                self.type_ref();
            }
            self.done();
            self.eat(T::Comma);
        }
        if !self.at(T::RPar) {
            self.wrong_until(
                "Expecting ')'",
                set(&[T::RPar, T::Colon, T::LBrace, T::RBrace, T::Eq, T::LineEnd]),
            );
        }
        self.eat(T::RPar);
        self.done();
    }

    /// `(a, b)` or `[a, b]`.
    pub fn destructuring(&mut self, follow: Set, recovery: Set, names: Destructuring) {
        self.in_newlines(false, |p| {
            let close = if p.at(T::LPar) { T::RPar } else { T::RBracket };
            p.advance();
            if !p.at_set(follow) {
                loop {
                    if p.at(T::Comma) {
                        p.wrong("Expecting a name", 1);
                    } else if p.at(close) {
                        p.missing("Expecting a name");
                        break;
                    }
                    p.destructured(close, follow, recovery, names);
                    if !p.eat(T::Comma) || p.at(close) {
                        break;
                    }
                }
            }
            p.expect_or(close, if close == T::RPar { "Expecting ')'" } else { "Expecting ']'" }, follow);
        });
    }

    fn destructured(&mut self, close: T, follow: Set, recovery: Set, names: Destructuring) {
        self.mark();
        match names {
            Destructuring::Full => {
                if self.at(T::Val) || self.at(T::Var) {
                    self.advance();
                } else {
                    self.missing_or_wrong("Expecting val or var keyword", recovery);
                }
            }
            Destructuring::ValOnly => {
                self.expect_or(T::Val, "Expecting val keyword", recovery);
            }
            Destructuring::Short { .. } => {
                self.modifiers(set(&[T::Comma, T::RPar, T::RBracket, T::Colon, T::Eq]));
            }
        }
        if names == (Destructuring::Short { mutable: true }) {
            self.style_name(MUTABLE);
        }
        self.note(Note::Local { mutable: names == (Destructuring::Short { mutable: true }) });
        self.expect_or(T::Ident, "Expecting a name", recovery);
        if self.eat(T::Colon) {
            self.type_ref_or(follow);
        }
        if self.at(T::Eq) && close == T::RPar {
            self.advance();
            self.simple_name();
        }
        self.done();
    }

    /// From `fun` on; false when it has a name and `unnamed` says that it
    /// can't.
    pub fn function(&mut self, unnamed: bool) -> bool {
        let start = self.at;
        let found = self.function_rest(unnamed);
        self.push(What::Note(Note::Function(start)));
        found
    }

    fn function_rest(&mut self, unnamed: bool) -> bool {
        self.advance();
        if self.at(T::RBrace) {
            self.missing("Function body expected");
            return true;
        }
        let mut parameters =
            self.at(T::Lt) && self.type_parameters(set(&[T::LBracket, T::LBrace, T::RBrace, T::LPar]));
        self.join.push(false);
        let receiver = self.receiver_type("Expecting '.' before a function name", FUNCTION_NAME_FOLLOW);
        if self.at(T::Ident) && unnamed {
            self.join.pop();
            return false;
        }
        if !self.at_set(FUNCTION_NAME_FOLLOW) {
            self.style_name(FUNCTION);
        }
        if !self.at_set(FUNCTION_NAME_FOLLOW) && !self.eat_or_backtick(T::Ident) {
            self.missing_or_wrong(
                if receiver { "Expecting function name" } else { "Expecting function name or receiver type" },
                FUNCTION_NAME_FOLLOW.or(BRACES).or(TOP_LEVEL_FIRST),
            );
        }
        self.join.pop();
        if self.at(T::Lt) {
            let mark = self.mark();
            self.type_parameters(VALUE_PARAMETERS_FOLLOW.or(set(&[T::LPar])));
            if parameters {
                // All of it when the `>` is missing, without what is blank after
                // it otherwise.
                let missing = matches!(self.items[..], [.., Item { what: What::Missing(_), .. }, _]);
                let mut end = self.at;
                while !missing && end > 0 && self.kinds[end - 1].is_blank() {
                    end -= 1;
                }
                self.back_to(mark);
                self.wrong("Only one type parameter list is allowed for a function", end - self.at.min(end));
            } else {
                self.drop(mark);
            }
            parameters = true;
        }
        if self.at(T::LPar) {
            self.value_parameters(false, false, VALUE_PARAMETERS_FOLLOW);
        } else {
            self.missing("Expecting '('");
        }
        if self.eat(T::Colon) {
            self.type_ref();
        }
        let contract = self.contract();
        self.type_constraints_of(parameters);
        if !contract {
            self.contract();
        }
        if !self.eat(T::Semicolon) && (self.at(T::Eq) || self.at(T::LBrace)) {
            self.function_body();
        }
        true
    }

    /// `List<String>.` before a name.
    fn receiver_type(&mut self, message: &'static str, name_follow: Set) -> bool {
        let mark = self.mark();
        let annotated = self.annotations(Annotations::DEFAULT);
        let dot = self.dot_after_receiver();
        match (annotated, dot) {
            (true, Some(_)) => self.back_to(mark),
            (true, None) => self.wrong_from(mark, "Annotations are not allowed in this position"),
            _ => self.drop(mark),
        }
        let Some(dot) = dot else { return false };
        let (stop, by) = (self.stop, self.by.take());
        self.stop = stop.min(dot);
        self.type_ref_alone();
        (self.stop, self.by) = (stop, by);
        if self.at_set(set(&[T::Dot, T::SafeAccess])) {
            self.advance();
        } else {
            self.missing_or_wrong(message, name_follow);
        }
        true
    }

    /// The last dot before the declaration's name, or the first one after a
    /// receiver in parentheses.
    fn dot_after_receiver(&mut self) -> Option<usize> {
        let mark = self.mark();
        let parenthesized = self.at(T::LPar);
        let (mut angles, mut others, mut dot) = (0i32, [0i32; 3], None);
        while !self.eof() {
            if angles == 0 && others == [0; 3] {
                if self.at_set(set(&[T::Dot, T::SafeAccess])) {
                    dot = Some(self.at);
                    if parenthesized {
                        break;
                    }
                }
                let name_ends = |p: &mut Self| {
                    p.at(T::Ident)
                        && !matches!(p.ahead(1), Some(T::Lt | T::Dot | T::SafeAccess | T::Quest))
                };
                let ends = self.at_set(AFTER_RECEIVER)
                    || if parenthesized {
                        !self.at(T::Quest) && !self.at(T::LPar) && !self.at(T::RPar)
                    } else {
                        self.at(T::LPar) || name_ends(self)
                    };
                if ends {
                    break;
                }
            }
            match self.kind() {
                Some(T::LPar) => others[0] += 1,
                Some(T::RPar) => others[0] -= 1,
                Some(T::LBrace) => others[1] += 1,
                Some(T::RBrace) => others[1] -= 1,
                Some(T::LBracket) => others[2] += 1,
                Some(T::RBracket) => others[2] -= 1,
                Some(T::Lt) => angles += 1,
                Some(T::Gt) => angles -= 1,
                _ => {}
            }
            self.advance();
        }
        self.back_to(mark);
        dot
    }

    fn contract(&mut self) -> bool {
        let found = self.eat(T::Contract);
        if found {
            self.contract_effects();
        }
        found
    }

    fn function_body(&mut self) {
        if self.at(T::LBrace) {
            self.block();
        } else if self.eat(T::Eq) {
            self.expression();
            self.eat(T::Semicolon);
        } else {
            self.missing("Expecting function body");
        }
    }

    /// A block, whose code is parsed later.
    pub fn block(&mut self) {
        let mark = self.mark();
        if self.at(T::LBrace) {
            self.code(mark, self.at, CodeKind::Block);
        } else {
            self.block_rest();
        }
    }

    pub fn block_now(&mut self) {
        self.mark();
        self.block_rest();
    }

    fn block_rest(&mut self) {
        self.in_newlines(true, |p| {
            p.expect(T::LBrace, "Expecting '{' to open a block");
            p.statements(false);
            p.expect(T::RBrace, "Expecting '}'");
        });
        self.done();
    }

    fn supertypes(&mut self) {
        self.mark();
        loop {
            if self.at(T::Comma) {
                self.wrong("Expecting a delegation specifier", 1);
                continue;
            }
            self.mark();
            self.type_ref();
            if self.eat(T::By) {
                let by = self.by.replace(self.newlines.len());
                self.expression();
                self.by = by;
            } else if self.at(T::LPar) {
                self.value_arguments();
            }
            self.done();
            if !self.eat(T::Comma) {
                break;
            }
        }
        self.done();
    }
}
