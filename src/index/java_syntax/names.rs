//! What the names in a file are, as far as the file itself tells
//! (`JavaNamesHighlightVisitor`): the parser notes what it declares and
//! where, and the names in expressions and types; they are looked up when
//! it is done.

use std::collections::HashMap;
use std::ops::Range;

use super::lexer::{T, Token};
use super::{Mark, Parser};

/// A style's name, as the editor's theme has them.
pub type Style = &'static str;

pub(super) const ANNOTATION: Style = "attribute";
pub(super) const CAPTURED: Style = "variable.captured";
pub(super) const FIELD: Style = "property";
pub(super) const FUNCTION: Style = "function";
pub(super) const KEYWORD: Style = "keyword";
pub(super) const REASSIGNED: Style = "variable.reassigned";
pub(super) const STATIC_FIELD: Style = "constant";
pub(super) const STATIC_METHOD: Style = "function.static";
pub(super) const TYPE_PARAMETER: Style = "type.parameter";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Declared {
    Field { is_static: bool },
    Method { is_static: bool },
    Class,
    TypeParameter,
    /// A local variable; whether it has a value from the start.
    Local { assigned: bool },
    Parameter,
}

impl Declared {
    fn is_variable(self) -> bool {
        matches!(self, Self::Field { .. } | Self::Local { .. } | Self::Parameter)
    }
}

pub(super) struct Declaration {
    /// The name's token.
    name: usize,
    what: Declared,
    /// The tokens where it is known by its name alone.
    pub scope: Range<usize>,
    /// `final`, or a field.
    fixed: bool,
    private: bool,
    /// `int x` and nothing more: it has no color before its `;`.
    unfinished: bool,
}

/// A class with a body.
struct ClassBody {
    /// Its name and what it extends and implements; the type of
    /// `new Name() { … }`.
    header: Range<usize>,
    body: Range<usize>,
    /// Whether the header starts with its own name.
    named: bool,
}

/// What a name in the code is used for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Use {
    /// `a`.
    Name,
    /// `a(…)`.
    Call,
    /// `….a`, after a name or not.
    Member { after_name: bool },
    /// `….a(…)`, and the name before the `.`.
    MemberCall { of: Option<usize> },
    /// `case A`.
    Case,
    /// `A::a`.
    MethodReference { of: usize },
    /// `this.a`.
    OfThis,
    /// The first name of a type.
    Type,
}

/// What a name may be that the file alone doesn't tell.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    /// An inherited field.
    Field,
    /// An inherited method, or one of several of the class's own.
    Method,
    /// `….A::a`, of the class A.
    MethodOf,
    /// A class, which may be an annotation's.
    Class,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unsure {
    pub range: Range<usize>,
    pub kind: Kind,
    /// The classes whose member it may be, the innermost first.
    pub classes: std::rc::Rc<[String]>,
}

/// What a name must not go out of to be the local variable's own.
struct Region {
    tokens: Range<usize>,
    kind: RegionKind,
}

enum RegionKind {
    Class,
    Lambda,
    /// `Name(…) { … }`: the arguments, which are still outside.
    Anonymous(Range<usize>),
}

#[derive(Default)]
pub(super) struct Names {
    /// Tokens with a color of their own.
    styled: Vec<(Range<usize>, Style)>,
    declarations: Vec<Declaration>,
    uses: Vec<(usize, Use)>,
    /// The names something is assigned to; whether what was there is used,
    /// too.
    writes: Vec<(usize, bool)>,
    regions: Vec<Region>,
    /// `import a.B`, and `import static a.B.c`.
    imports: Vec<(usize, bool)>,
    classes: Vec<ClassBody>,
}

/// How much of it there was at a place.
#[derive(Clone, Copy)]
pub(super) struct NamesMark([usize; 7]);

impl Names {
    pub fn mark(&self) -> NamesMark {
        NamesMark([self.styled.len(), self.declarations.len(), self.uses.len(), self.writes.len(), self.regions.len(), self.imports.len(), self.classes.len()])
    }

    pub fn back_to(&mut self, NamesMark([styled, declarations, uses, writes, regions, imports, classes]): NamesMark) {
        self.styled.truncate(styled);
        self.declarations.truncate(declarations);
        self.uses.truncate(uses);
        self.writes.truncate(writes);
        self.regions.truncate(regions);
        self.imports.truncate(imports);
        self.classes.truncate(classes);
    }
}

impl Parser<'_> {
    /// Colors the tokens from `start` up to the next one.
    pub(super) fn style_from(&mut self, start: usize, style: Style) {
        if start < self.at {
            self.names.styled.push((start..self.at, style));
        }
    }

    /// The next `n` tokens are a keyword here.
    pub(super) fn keyword(&mut self, n: usize) {
        self.names.styled.push((self.at..self.at + n, KEYWORD));
    }

    pub(super) fn declares(&mut self, name: usize, what: Declared, fixed: bool) {
        let scope = match what {
            Declared::Local { .. } | Declared::Parameter | Declared::TypeParameter => name..self.scope_end,
            _ => self.class_body.clone(),
        };
        self.names.declarations.push(Declaration { name, what, scope, fixed, private: false, unfinished: false });
    }

    /// The last declaration is a `private` one.
    pub(super) fn declared_private(&mut self) {
        if let Some(last) = self.names.declarations.last_mut() {
            last.private = true;
        }
    }

    /// The last declaration is a variable's name with an error after it.
    pub(super) fn declared_unfinished(&mut self) {
        if let Some(last) = self.names.declarations.last_mut() {
            last.unfinished = true;
        }
    }

    /// The last declaration is `x = ` without a value.
    pub(super) fn declared_unassigned(&mut self) {
        if let Some(Declaration { what: Declared::Local { assigned }, .. }) = self.names.declarations.last_mut() {
            *assigned = false;
        }
    }

    /// `header` is a class's, with its body from `body` up to the next token.
    pub(super) fn class_known(&mut self, header: Range<usize>, body: usize, named: bool) {
        self.names.classes.push(ClassBody { header, body: body..self.at, named });
    }

    /// The local variables since `mark` are known up to here only.
    pub(super) fn end_scope(&mut self, mark: Mark) {
        let end = self.at;
        for declaration in self.names.declarations.iter_mut().skip(mark.names.0[1]) {
            let local = matches!(declaration.what, Declared::Local { .. } | Declared::Parameter | Declared::TypeParameter);
            if local && declaration.name < end {
                declaration.scope.end = declaration.scope.end.min(end);
            }
        }
    }

    /// The parts of a record since `mark` are its fields, in this body.
    pub(super) fn record_components_in(&mut self, mark: Mark, body: Range<usize>) {
        for declaration in self.names.declarations.iter_mut().skip(mark.names.0[1]) {
            if matches!(declaration.what, Declared::Field { .. }) {
                declaration.scope = body.clone();
            }
        }
    }

    fn uses(&mut self, name: usize, what: Use) {
        self.names.uses.push((name, what));
    }

    /// The name before the next token starts an expression.
    pub(super) fn uses_name(&mut self) {
        let what = if self.is(T::LParen) { Use::Call } else { Use::Name };
        self.uses(self.at - 1, what);
    }

    /// The name before the next token follows a `.`, itself after `this`,
    /// the name `of` or something else.
    pub(super) fn uses_member(&mut self, of_this: bool, of: Option<usize>) {
        let what = match self.is(T::LParen) {
            true if of_this => Use::Call,
            true => Use::MemberCall { of },
            false if of_this => Use::OfThis,
            false => Use::Member { after_name: of == Some(self.at.saturating_sub(3)) },
        };
        self.uses(self.at - 1, what);
    }

    /// The name before the next token follows `of::`.
    pub(super) fn uses_method_reference(&mut self, of: usize) {
        self.uses(self.at - 1, Use::MethodReference { of });
    }

    /// The value of a `case` from `start` on is a constant when it is a name
    /// alone.
    pub(super) fn uses_case(&mut self, start: usize) {
        if let Some((_, what)) = self.names.uses.last_mut().filter(|(name, what)| *name == start && self.at == start + 1 && *what == Use::Name) {
            *what = Use::Case;
        }
    }

    pub(super) fn uses_type(&mut self, name: usize) {
        self.uses(name, Use::Type);
    }

    /// The expression from `start` on is assigned to, when it is a name.
    pub(super) fn writes(&mut self, start: usize, reads: bool) {
        if self.at == start + 1 && self.tokens[start].kind == T::Ident {
            self.names.writes.push((start, reads));
        }
    }

    pub(super) fn imports_name(&mut self, is_static: bool) {
        if self.tokens[self.at - 1].kind == T::Ident {
            self.names.imports.push((self.at - 1, is_static));
        }
    }

    pub(super) fn class_region(&mut self, start: usize) {
        self.names.regions.push(Region { tokens: start..self.at, kind: RegionKind::Class });
    }

    pub(super) fn lambda_region(&mut self, start: usize) {
        self.names.regions.push(Region { tokens: start..self.at, kind: RegionKind::Lambda });
    }

    pub(super) fn anonymous_region(&mut self, start: usize, arguments: Range<usize>) {
        self.names.regions.push(Region { tokens: start..self.at, kind: RegionKind::Anonymous(arguments) });
    }

    /// The names that take other files to be told.
    pub(super) fn unsure(self) -> Vec<Unsure> {
        Lookup::new(self.text, &self.tokens, &self.names).unsure()
    }

    /// Every token's type and the names with a color.
    pub(super) fn named(self) -> (Vec<Token>, Vec<(Range<usize>, Style)>) {
        let styled = Lookup::new(self.text, &self.tokens, &self.names).styles();
        (self.tokens, styled)
    }
}

/// A declaration and the tokens where its name alone means it.
struct Known {
    declaration: usize,
    scope: Range<usize>,
    /// From a class that the one with this body extends.
    inherited: bool,
}

struct Lookup<'a> {
    text: &'a str,
    tokens: &'a [Token],
    names: &'a Names,
    by_name: HashMap<&'a str, Vec<Known>>,
    /// Imported names; whether by a static import.
    imports: HashMap<&'a str, bool>,
    /// The innermost region of every token, and what each is in.
    region_at: Vec<Option<usize>>,
    region_in: Vec<Option<usize>>,
}

impl<'a> Lookup<'a> {
    fn new(text: &'a str, tokens: &'a [Token], names: &'a Names) -> Self {
        let word = |at: usize| &text[tokens[at].start..tokens[at].end];
        let mut by_name: HashMap<&str, Vec<Known>> = HashMap::new();
        for (index, declaration) in names.declarations.iter().enumerate() {
            by_name.entry(word(declaration.name)).or_default().push(Known { declaration: index, scope: declaration.scope.clone(), inherited: false });
        }
        for (body, member) in inherited(names, tokens, word) {
            by_name.entry(word(names.declarations[member].name)).or_default().push(Known { declaration: member, scope: body, inherited: true });
        }
        let imports = names.imports.iter().map(|(at, is_static)| (word(*at), *is_static)).collect();

        let mut order: Vec<usize> = (0..names.regions.len()).collect();
        order.sort_by_key(|r| (names.regions[*r].tokens.start, std::cmp::Reverse(names.regions[*r].tokens.end)));
        let (mut region_at, mut region_in) = (vec![None; tokens.len()], vec![None; names.regions.len()]);
        let (mut open, mut next): (Vec<usize>, _) = (Vec::new(), 0);
        for (at, slot) in region_at.iter_mut().enumerate() {
            while open.last().is_some_and(|r| names.regions[*r].tokens.end <= at) {
                open.pop();
            }
            while let Some(region) = order.get(next).filter(|r| names.regions[**r].tokens.start <= at) {
                region_in[*region] = open.last().copied();
                open.push(*region);
                next += 1;
            }
            *slot = open.last().copied();
        }
        Self { text, tokens, names, by_name, imports, region_at, region_in }
    }

    fn word(&self, at: usize) -> &'a str {
        &self.text[self.tokens[at].start..self.tokens[at].end]
    }

    fn styles(self) -> Vec<(Range<usize>, Style)> {
        let mut out = self.names.styled.clone();
        let declarations = &self.names.declarations;

        let mut writes = vec![(0, false); declarations.len()];
        for (name, reads) in &self.names.writes {
            if let Some(variable) = self.variable(*name) {
                writes[variable].0 += 1;
                writes[variable].1 |= reads;
            }
        }
        let reassigned: Vec<bool> = declarations
            .iter()
            .zip(writes)
            .map(|(declaration, (count, reads))| match declaration.what {
                _ if declaration.fixed => false,
                Declared::Parameter | Declared::Local { assigned: true } => count > 0,
                // Which of several values it has first depends on the
                // code's flow.
                Declared::Local { assigned: false } => reads,
                _ => false,
            })
            .collect();

        for (declaration, reassigned) in declarations.iter().zip(&reassigned) {
            let style = match declaration.what {
                _ if declaration.unfinished => continue,
                Declared::Field { is_static: true } => STATIC_FIELD,
                Declared::Field { is_static: false } => FIELD,
                Declared::Method { .. } => FUNCTION,
                Declared::TypeParameter => TYPE_PARAMETER,
                Declared::Local { .. } | Declared::Parameter if *reassigned => REASSIGNED,
                _ => continue,
            };
            out.push((declaration.name..declaration.name + 1, style));
        }
        for (name, is_static) in &self.names.imports {
            let word = self.word(*name);
            let is_field = || self.names.uses.iter().any(|(at, what)| *what == Use::Name && self.word(*at) == word && self.is_imported_field(*at));
            if *is_static && (!is_class_name(word) || is_field()) {
                let is_field = self.is_constant(*name) || is_field();
                out.push((*name..*name + 1, if is_field { STATIC_FIELD } else { STATIC_METHOD }));
            }
        }
        for (name, what) in &self.names.uses {
            let name = *name;
            let style = match what {
                Use::Case if self.variable(name).is_none() => Some(STATIC_FIELD),
                Use::Name | Use::Case => match self.variable(name) {
                    Some(variable) => {
                        if matches!(declarations[variable].what, Declared::Local { .. } | Declared::Parameter) {
                            if self.is_captured(name, declarations[variable].name) {
                                out.push((name..name + 1, CAPTURED));
                            }
                            reassigned[variable].then_some(REASSIGNED)
                        } else {
                            Some(self.field_style(variable))
                        }
                    }
                    None => (self.is_imported_field(name) || self.is_constant(name)).then_some(STATIC_FIELD),
                },
                Use::OfThis => Some(self.find(name, |d| matches!(d, Declared::Field { .. })).map_or(FIELD, |field| self.field_style(field))),
                Use::Call => {
                    let is_static = match self.method(name) {
                        Some(is_static) => is_static,
                        None => self.imports.get(self.word(name)) == Some(&true),
                    };
                    is_static.then_some(STATIC_METHOD)
                }
                Use::MemberCall { of } => of.is_some_and(|of| self.is_class(of)).then_some(STATIC_METHOD),
                Use::MethodReference { of } => self.is_static_in(name, *of).then_some(STATIC_METHOD),
                Use::Member { after_name: false } => Some(FIELD),
                Use::Member { after_name: true } => self.member(name),
                Use::Type => self.find(name, |d| matches!(d, Declared::Class | Declared::TypeParameter)).filter(|d| declarations[*d].what == Declared::TypeParameter).map(|_| TYPE_PARAMETER),
            };
            out.extend(style.map(|style| (name..name + 1, style)));
        }
        out
    }

    fn unsure(self) -> Vec<Unsure> {
        let mut around: HashMap<Option<usize>, std::rc::Rc<[String]>> = HashMap::new();
        let mut out = Vec::new();
        let mut add = |name: usize, kind: Kind, classes: std::rc::Rc<[String]>| out.push(Unsure { range: self.tokens[name].start..self.tokens[name].end, kind, classes });
        for (name, is_static) in &self.names.imports {
            if !is_static && self.word(*name).starts_with(char::is_uppercase) {
                add(*name, Kind::Class, [].into());
            }
        }
        for (name, what) in &self.names.uses {
            let name = *name;
            let kind = match what {
                Use::Name if self.variable(name).is_none() && !self.is_imported_field(name) && !self.is_constant(name) && !self.is_class(name) => Kind::Field,
                Use::Call if self.is_unsure_call(name) => Kind::Method,
                Use::Type | Use::Name if self.is_class(name) && self.find(name, |d| d == Declared::TypeParameter).is_none() => {
                    add(name, Kind::Class, [].into());
                    continue;
                }
                Use::MethodReference { of } if self.is_class(*of) && !self.is_class_here(*of) => {
                    let mut first = *of;
                    while self.word_before(first).is_some_and(is_class_name) {
                        first -= 2;
                    }
                    let class: Vec<&str> = (first..=*of).step_by(2).map(|at| self.word(at)).collect();
                    add(name, Kind::MethodOf, [class.join(".")].into());
                    continue;
                }
                _ => continue,
            };
            let classes = &self.names.classes;
            let innermost = (0..classes.len()).filter(|c| classes[*c].body.contains(&name)).max_by_key(|c| classes[*c].body.start);
            let classes = around.entry(innermost).or_insert_with(|| self.classes_around(name).into()).clone();
            add(name, kind, classes);
        }
        out
    }

    /// Whether the method called by its name alone isn't one of the file's,
    /// or one of several, not all of them static.
    fn is_unsure_call(&self, name: usize) -> bool {
        let Some(known) = self.by_name.get(self.word(name)) else { return self.imports.get(self.word(name)) != Some(&true) };
        let of = |known: &Known| self.names.declarations[known.declaration].what;
        let mut here = known.iter().filter(|known| known.scope.contains(&name) && matches!(of(known), Declared::Method { .. })).map(of);
        match here.next() {
            Some(first) => here.any(|other| other != first),
            None => self.imports.get(self.word(name)) != Some(&true),
        }
    }

    fn is_class_here(&self, name: usize) -> bool {
        self.names.classes.iter().any(|class| class.named && self.word(class.header.start) == self.word(name))
    }

    /// The classes around `name`, the innermost first: `Dialog.Builder`, an
    /// anonymous one by what it extends.
    fn classes_around(&self, name: usize) -> Vec<String> {
        let mut around: Vec<&ClassBody> = self.names.classes.iter().filter(|class| class.body.contains(&name)).collect();
        around.sort_by_key(|class| class.body.start);
        let mut outer = String::new();
        let mut out = Vec::new();
        for class in around {
            let start = class.header.start;
            if class.named {
                if !outer.is_empty() {
                    outer.push('.');
                }
                outer.push_str(self.word(start));
                out.push(outer.clone());
            } else {
                let mut last = start;
                while self.is_name_after_dot(last + 2) {
                    last += 2;
                }
                out.push((start..=last).step_by(2).map(|at| self.word(at)).collect::<Vec<_>>().join("."));
                outer.clear();
            }
        }
        out.reverse();
        out
    }

    fn field_style(&self, field: usize) -> Style {
        if self.names.declarations[field].what == (Declared::Field { is_static: true }) { STATIC_FIELD } else { FIELD }
    }

    /// The innermost declaration known at `name` by its word.
    fn find(&self, name: usize, of: impl Fn(Declared) -> bool) -> Option<usize> {
        let known = self.by_name.get(self.word(name))?.iter();
        let here = known.filter(|known| known.scope.contains(&name) && of(self.names.declarations[known.declaration].what));
        here.max_by_key(|known| (known.scope.start, !known.inherited)).map(|known| known.declaration)
    }

    fn variable(&self, name: usize) -> Option<usize> {
        self.find(name, Declared::is_variable)
    }

    /// Whether the method called by its name alone is static.
    fn method(&self, name: usize) -> Option<bool> {
        self.find(name, |d| matches!(d, Declared::Method { .. })).map(|index| self.names.declarations[index].what == Declared::Method { is_static: true })
    }

    /// Whether it is a static method of the class `of`, one of this file.
    fn is_static_in(&self, name: usize, of: usize) -> bool {
        let class = self.names.classes.iter().find(|class| class.named && self.word(class.header.start) == self.word(of));
        class.is_some_and(|class| {
            let known = self.by_name.get(self.word(name)).into_iter().flatten();
            known.filter(|known| known.scope == class.body).any(|known| self.names.declarations[known.declaration].what == Declared::Method { is_static: true })
        })
    }

    /// `….A` after a name.
    fn member(&self, name: usize) -> Option<Style> {
        let (word, before) = (self.word(name), name - 2);
        if self.is_class(before) {
            // `R.string` is a class, too.
            let is_class = (is_class_name(word) || self.word(before) == "R") && self.is_qualifier(name);
            return (!is_class).then_some(STATIC_FIELD);
        }
        if self.word_before(before) == Some("R") {
            return Some(STATIC_FIELD);
        }
        // `java.util.List`.
        let mut last = name;
        while self.is_name_after_dot(last + 2) {
            last += 2;
        }
        let first = self.first_name(name);
        if self.variable(first).is_none() && (first..=last).step_by(2).any(|at| is_class_name(self.word(at))) && !(first..name).step_by(2).any(|at| is_class_name(self.word(at)) || self.is_constant(at)) {
            return None;
        }
        Some(FIELD)
    }

    fn is_name_after_dot(&self, at: usize) -> bool {
        self.tokens.get(at).is_some_and(|t| t.kind == T::Ident) && self.tokens[at - 1].kind == T::Dot
    }

    fn word_before(&self, name: usize) -> Option<&'a str> {
        (name >= 2 && self.is_name_after_dot(name) && self.tokens[name - 2].kind == T::Ident).then(|| self.word(name - 2))
    }

    /// Where `a.b.c` starts.
    fn first_name(&self, mut name: usize) -> usize {
        while self.word_before(name).is_some() {
            name -= 2;
        }
        name
    }

    /// Whether more of the name follows: `A.` or `A::`.
    fn is_qualifier(&self, name: usize) -> bool {
        self.tokens.get(name + 1).is_some_and(|t| matches!(t.kind, T::Dot | T::DoubleColon))
    }

    /// Whether a name not declared here is a static import's field.
    fn is_imported_field(&self, name: usize) -> bool {
        self.imports.get(self.word(name)) == Some(&true) && !(is_class_name(self.word(name)) && self.is_qualifier(name))
    }

    /// Whether the name is a class's, by how it looks when the file doesn't
    /// say.
    fn is_class(&self, name: usize) -> bool {
        let word = self.word(name);
        if self.tokens[name].kind != T::Ident || !word.starts_with(char::is_uppercase) {
            return false;
        }
        let after_dot = name > 0 && self.tokens[name - 1].kind == T::Dot;
        if !after_dot && self.variable(name).is_some() {
            return false;
        }
        is_class_name(word) || !after_dot && (self.imports.get(word) == Some(&false) || self.find(name, |d| d == Declared::Class).is_some())
    }

    /// `MAX_SIZE`, which isn't known to be a class.
    fn is_constant(&self, name: usize) -> bool {
        let word = self.word(name);
        word.len() > 1 && word.starts_with(|c: char| c.is_uppercase() || c == '_') && !is_class_name(word) && word.chars().any(char::is_uppercase) && !self.is_class(name)
    }

    /// Whether the local variable declared at `declared` is another method's
    /// (`highlightImplicitAnonymousClassParameter`).
    fn is_captured(&self, name: usize, declared: usize) -> bool {
        let mut region = self.region_at[name];
        while let Some(index) = region {
            let Region { tokens, kind } = &self.names.regions[index];
            if tokens.contains(&declared) {
                return false;
            }
            match kind {
                RegionKind::Class => return false,
                RegionKind::Anonymous(arguments) if arguments.contains(&name) => {}
                _ => return true,
            }
            region = self.region_in[index];
        }
        false
    }
}

/// `List` or `R`, not `list` or `MAX`.
fn is_class_name(word: &str) -> bool {
    word.starts_with(char::is_uppercase) && (word.chars().count() == 1 || word.chars().any(char::is_lowercase))
}

/// The members that classes have from others of the same file: the body
/// they are known in, and the declaration.
fn inherited<'a>(names: &Names, tokens: &[Token], word: impl Fn(usize) -> &'a str) -> Vec<(Range<usize>, usize)> {
    let classes = &names.classes;
    let mut by_name: HashMap<&str, usize> = HashMap::new();
    for (index, class) in classes.iter().enumerate().filter(|(_, class)| class.named) {
        by_name.entry(word(class.header.start)).or_insert(index);
    }
    let supers: Vec<Vec<usize>> = classes
        .iter()
        .map(|class| {
            let mut depth = 0;
            let types = class.header.clone().skip(usize::from(class.named)).filter(|at| {
                match tokens[*at].kind {
                    T::Lt => depth += 1,
                    T::Gt => depth -= 1,
                    T::Ident => return depth == 0 && tokens.get(at + 1).is_none_or(|t| t.kind != T::Dot),
                    _ => {}
                }
                false
            });
            types.filter_map(|at| by_name.get(word(at)).copied()).collect()
        })
        .collect();
    if supers.iter().all(Vec::is_empty) {
        return Vec::new();
    }
    let mut members: HashMap<usize, Vec<usize>> = HashMap::new();
    for (index, declaration) in names.declarations.iter().enumerate() {
        if matches!(declaration.what, Declared::Field { .. } | Declared::Method { .. }) && !declaration.private {
            members.entry(declaration.scope.start).or_default().push(index);
        }
    }
    let mut out = Vec::new();
    for (index, class) in classes.iter().enumerate() {
        let mut seen = vec![index];
        let mut next = 0;
        while next < seen.len() {
            for of in &supers[seen[next]] {
                if !seen.contains(of) {
                    seen.push(*of);
                    out.extend(members.get(&classes[*of].body.start).into_iter().flatten().map(|member| (class.body.clone(), *member)));
                }
            }
            next += 1;
        }
    }
    out
}
