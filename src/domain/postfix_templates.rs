//! Postfix completion (IntelliJ's `KotlinPostfixTemplateProvider` and
//! `JavaPostfixTemplateProvider`):
//! `expr.key` becomes a template around the expression (`user.nn` →
//! `if (user != null) { | }`), by Tab or from the completion popup, which
//! lists those whose key starts with the typed word
//! (`PostfixTemplatesCompletionProvider`; its exact matcher is only what
//! IntelliJ's own tests see).

use std::borrow::Cow;
use std::cell::OnceCell;
use std::ops::Range;

use super::live_templates::{Template, Var};
use super::surround::Surrounder;

/// What a postfix template does to `expr`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// A live template; the expression is its `$SELECTION$`.
    Template(&'static str),
    /// Introduce Variable on the expression, `val` or (`true`) `var`.
    Introduce(bool),
    /// Surround With on the expression (`when`: its enum's branches,
    /// `try`: a catch for each exception it throws).
    Surround(Surrounder),
    /// Introduce Field on the expression (`.field`).
    IntroduceField,
}

/// The type a template wants of the expression (`ExpressionTypeFilter`),
/// as far as it shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ty {
    Any,
    Boolean,
    /// Kotlin's `if` and `else`: a `Boolean?` too.
    AnyBoolean,
    /// Kotlin: marked nullable (`nn`, `null`).
    Nullable,
    /// Kotlin: not `Unit` (`sout`).
    NotUnit,
    /// Kotlin: an object worth a `with`.
    With,
    /// Kotlin: an array passed as an argument (`spread`).
    Spread,
    /// Kotlin: a collection, a map, a string… (`iter`).
    Iterated,
    /// Those, or an iterator (`for`).
    Loop,
    /// An `Int`: the number loops.
    Int,
    /// What iterates over things to destructure: a map, pairs, data
    /// classes (`for destructuring`).
    Destructuring,
    /// Java: not a primitive (`nn`, `synchronized`).
    NotPrimitive,
    /// Java: an array or an `Iterable` (`for`).
    Iterable,
    /// Java: an `int` / `long` / `byte`, an array or a `List` (`fori`).
    Indexed,
    /// Java: a `Throwable` (`throw`).
    Throwable,
    /// Java: a `String` (`format`).
    Str,
    /// Java: an array (`stream`).
    Array,
    /// Java: a class name, or a call to one (`new`).
    Constructor,
    /// Java: an array of references (`toList`).
    ReferenceArray,
    /// Java: a `java.util.Collection` (`toList`, `toSet`).
    Collection,
    /// Java: a `java.time.LocalDate` (`toSqlDate`).
    LocalDate,
    /// Java: a `java.util.Date` (`toLocalDate`).
    UtilDate,
    /// Java: what a `switch` takes: a reference or a small integer.
    Switchable,
    /// Java: an `AutoCloseable` (`twr`).
    Closeable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Postfix {
    pub key: &'static str,
    /// The popup's grey text at the right (`getExample`).
    pub example: &'static str,
    pub action: Action,
    /// Only where the expression is a whole statement (`StatementFilter`).
    pub statement: bool,
    /// The expression's type it applies to.
    pub ty: Ty,
}

impl Postfix {
    /// What goes in the template is the expression negated.
    pub fn negates(&self) -> bool {
        matches!(self.key, "else" | "unless" | "not")
    }
}

const fn t(key: &'static str, example: &'static str, value: &'static str, statement: bool, ty: Ty) -> Postfix {
    Postfix { key, example, action: Action::Template(value), statement, ty }
}

const fn s(key: &'static str, example: &'static str, surrounder: Surrounder, statement: bool) -> Postfix {
    Postfix { key, example, action: Action::Surround(surrounder), statement, ty: Ty::Any }
}

/// IntelliJ's Kotlin postfix templates (`KotlinPostfixTemplateProvider`),
/// in its order; `fori` / `forr` twice, for what is iterated and for an
/// `Int`; `for` twice too, `for destructuring` first (Tab takes it where
/// both apply, as IntelliJ's `findApplicableTemplate` the first).
pub const KOTLIN: &[Postfix] = &[
    t("if", "if (expr) {}", "if ($SELECTION$) {\n$END$\n}", true, Ty::AnyBoolean),
    t("else", "if (!expr) {}", "if ($SELECTION$) {\n$END$\n}", true, Ty::AnyBoolean),
    t("par", "(expr)", "($SELECTION$)$END$", false, Ty::Any),
    t("assert", "assert(expr)", "assert($SELECTION$)$END$", true, Ty::Boolean),
    t("sout", "println(expr)", "println($SELECTION$)$END$", true, Ty::NotUnit),
    t("with", "with(expr) {}", "with($SELECTION$) {\n$END$\n}", true, Ty::With),
    t("while", "while(expr) {}", "while($SELECTION$) {\n$END$\n}", true, Ty::Boolean),
    t("return", "return expr", "return $SELECTION$$END$", true, Ty::Any),
    t("spread", "*expr", "*$SELECTION$$END$", false, Ty::Spread),
    t("for", "for ((key, value) in expr) {}", "for (($COMPONENTS$) in $SELECTION$) {\n$END$\n}", true, Ty::Destructuring),
    t("for", "for (item in expr) {}", "for ($NAME$ in $SELECTION$) {\n$END$\n}", true, Ty::Loop),
    t("iter", "for (item in expr) {}", "for ($NAME$ in $SELECTION$) {\n$END$\n}", true, Ty::Iterated),
    t(
        "itor",
        "val iterator = expr.iterator(); while (iterator.hasNext()) { val next = iterator.next() }",
        "val $ITERATOR$ = $SELECTION$.iterator()\nwhile ($ITERATOR$.hasNext()) {\nval $NEXT$ = $ITERATOR$.next()\n$END$\n}",
        true,
        Ty::Iterated,
    ),
    t("forr", "for (item in expr.reversed())", "for ($NAME$ in $SELECTION$.reversed()) {\n$END$\n}", true, Ty::Iterated),
    t("fori", "for ((index, name) in expr.withIndex())", "for (($INDEX$, $NAME$) in $SELECTION$.withIndex()) {\n$END$\n}", true, Ty::Iterated),
    t("fori", "for (i in 0 until number)", "for ($I$ in 0 until $SELECTION$) {\n$END$\n}", true, Ty::Int),
    t("forr", "for (i in number downTo 0)", "for ($I$ in $SELECTION$ downTo 0) {\n$END$\n}", true, Ty::Int),
    t("listOf", "listOf(expr)", "listOf($SELECTION$)$END$", false, Ty::Any),
    t("setOf", "setOf(expr)", "setOf($SELECTION$)$END$", false, Ty::Any),
    t("arrayOf", "arrayOf(expr)", "arrayOf($SELECTION$)$END$", false, Ty::Any),
    t("sequenceOf", "sequenceOf(expr)", "sequenceOf($SELECTION$)$END$", false, Ty::Any),
    t("unless", "if (!expr) {}", "if ($SELECTION$) {\n$END$\n}", true, Ty::Boolean),
    t("notnull", "if (expr != null) {}", "if ($SELECTION$ != null) {\n$END$\n}", true, Ty::Nullable),
    t("nn", "if (expr != null) {}", "if ($SELECTION$ != null) {\n$END$\n}", true, Ty::Nullable),
    t("null", "if (expr == null) {}", "if ($SELECTION$ == null) {\n$END$\n}", true, Ty::Nullable),
    s("try", "try { code } catch (e: Exception) { }", Surrounder::TryCatchExpression, true),
    s("when", "when (expr)", Surrounder::When, false),
    t("not", "!expr", "$SELECTION$$END$", false, Ty::Boolean),
    Postfix { key: "val", example: "val name = expression", action: Action::Introduce(false), statement: false, ty: Ty::Any },
    Postfix { key: "var", example: "var name = expression", action: Action::Introduce(true), statement: false, ty: Ty::Any },
    t("arg", "functionCall(expr)", "$CALL$($SELECTION$$END$)", true, Ty::Any),
];

/// IntelliJ's Java postfix templates (`JavaPostfixTemplateProvider`), in
/// the popup's (alphabetical) order. Not here: `iop` (Java 25's `IO`),
/// and `!`, `not` by another key.
pub const JAVA: &[Postfix] = &[
    t("arg", "functionCall(expr)", "$CALL$($SELECTION$$END$)", false, Ty::Any),
    t("assert", "assert expr", "assert $SELECTION$;$END$", true, Ty::Boolean),
    s("cast", "((SomeType) expr)", Surrounder::Cast, false),
    t("castvar", "T name = (T)expr", "$TYPE$ $NAME$ = ($TYPE$) $SELECTION$;$END$", true, Ty::Any),
    t("else", "if (!expr)", "if ($SELECTION$) {\n$END$\n}", true, Ty::Boolean),
    Postfix { key: "field", example: "myField = expr", action: Action::IntroduceField, statement: false, ty: Ty::Any },
    t("for", "for (T item : expr)", "for ($TYPE$ $NAME$ : $SELECTION$) {\n$END$\n}", true, Ty::Iterable),
    t("format", "String.format(expr)", "String.format($SELECTION$, $END$)", false, Ty::Str),
    t("fori", "for (int i = 0; i < expr.length; i++)", "for ($TYPE$ $I$ = 0; $I$ < $BOUND$; $I$++) {\n$END$\n}", true, Ty::Indexed),
    t("forr", "for (int i = expr.length-1; i >= 0; i--)", "for ($TYPE$ $I$ = $BOUND$; $I$ $SIGN$ 0; $I$--) {\n$END$\n}", true, Ty::Indexed),
    t("if", "if (expr)", "if ($SELECTION$) {\n$END$\n}", true, Ty::Boolean),
    t("inst", "expr instanceof Type ? ((Type) expr). : null", "$SELECTION$ instanceof $TYPE$ ? (($TYPE$) $SELECTION$)$END$ : null;", false, Ty::NotPrimitive),
    t("instanceof", "expr instanceof Type ? ((Type) expr). : null", "$SELECTION$ instanceof $TYPE$ ? (($TYPE$) $SELECTION$)$END$ : null;", false, Ty::NotPrimitive),
    t("iter", "for (T item : expr)", "for ($TYPE$ $NAME$ : $SELECTION$) {\n$END$\n}", true, Ty::Iterable),
    t("lambda", "() -> expr", "() -> $SELECTION$$END$", true, Ty::Any),
    t("new", "new T()", "new $SELECTION$($END$)", false, Ty::Constructor),
    t("nn", "if (expr != null)", "if ($SELECTION$ != null) {\n$END$\n}", true, Ty::NotPrimitive),
    t("not", "!expr", "$SELECTION$$END$", false, Ty::Boolean),
    t("notnull", "if (expr != null)", "if ($SELECTION$ != null) {\n$END$\n}", true, Ty::NotPrimitive),
    t("null", "if (expr == null)", "if ($SELECTION$ == null) {\n$END$\n}", true, Ty::NotPrimitive),
    t("opt", "Optional.ofNullable(expr)", "$OPTIONAL$($SELECTION$)$END$", false, Ty::Any),
    t("par", "(expr)", "($SELECTION$)$END$", false, Ty::Any),
    t("reqnonnull", "Objects.requireNonNull(expr)", "Objects.requireNonNull($SELECTION$)$END$", false, Ty::NotPrimitive),
    t("return", "return expr", "return $SELECTION$;$END$", true, Ty::Any),
    t("serr", "System.err.println(expr)", "System.err.println($SELECTION$);$END$", true, Ty::Any),
    t("souf", "System.out.printf(\"\", expr)", "System.out.printf(\"$END$\", $SELECTION$);", true, Ty::Any),
    t("sout", "System.out.println(expr)", "System.out.println($SELECTION$);$END$", true, Ty::Any),
    t("soutv", "System.out.println(expr)", "System.out.println(\"$COPY$ = \" + $SELECTION$);$END$", true, Ty::Any),
    t("stream", "Arrays.stream(expr)", "Arrays.stream($SELECTION$)$END$", false, Ty::Array),
    t("switch", "switch(expr)", "switch ($SELECTION$) {\n$END$\n}", true, Ty::Switchable),
    t("synchronized", "synchronized (expr)", "synchronized ($SELECTION$) {\n$END$\n}", true, Ty::NotPrimitive),
    t("throw", "throw expr", "throw $SELECTION$;$END$", true, Ty::Throwable),
    t("toList", "Arrays.asList(exp)", "Arrays.asList($SELECTION$)$END$", false, Ty::ReferenceArray),
    t("toList", "List.of(exp)", "List.of($SELECTION$)$END$", false, Ty::ReferenceArray),
    t("toList", "new ArrayList<>(exp)", "new ArrayList<>($SELECTION$)$END$", false, Ty::Collection),
    t("toLocalDate", "LocalDate.ofInstant(exp.toInstant(), zoneId)", "LocalDate.ofInstant($SELECTION$.toInstant(), $END$)", false, Ty::UtilDate),
    t("toSet", "new HashSet<>(exp)", "new HashSet<>($SELECTION$)$END$", false, Ty::Collection),
    t("toSqlDate", "java.sql.Date.valueOf(exp)", "java.sql.Date.valueOf($SELECTION$)$END$", false, Ty::LocalDate),
    s("try", "try { exp } catch(Exception e)", Surrounder::TryCatch, true),
    t("twr", "try(Type f = new Type())", "try ($TYPE$ $NAME$ = $SELECTION$) {\n$END$\n}", true, Ty::Closeable),
    Postfix { key: "var", example: "T name = expr", action: Action::Introduce(false), statement: false, ty: Ty::Any },
    t("while", "while (expr)", "while ($SELECTION$) {\n$END$\n}", true, Ty::Boolean),
];

/// What is asked of the code around the expression.
pub struct Code<'a> {
    /// The type of the expression at a range, where it can be told.
    pub type_of: &'a dyn Fn(Range<usize>) -> Option<String>,
    /// A data class's visible properties.
    pub data_class: &'a dyn Fn(&str) -> Option<Vec<String>>,
    /// Whether values of a class of the project or a library are iterated.
    pub iterates: &'a dyn Fn(&str) -> Option<bool>,
    /// Whether values of a Java class are `AutoCloseable`.
    pub closes: &'a dyn Fn(&str) -> Option<bool>,
    /// The expressions that end where the one at a range does, itself
    /// first, then those around it (`b`, `a == b`); none when the code
    /// there can't be read.
    pub operands: &'a dyn Fn(Range<usize>) -> Vec<Operand>,
}

/// An expression a template may be put around.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Operand {
    pub range: Range<usize>,
    /// A whole statement (`StatementFilter`, Java's `selectorTopmost`);
    /// None when the code there doesn't say.
    pub statement: Option<bool>,
    /// It has a `!` before it already.
    pub negated: bool,
    /// The start of the local declaration it is the whole value of
    /// (Java's `.try` goes around that too).
    pub declaration: Option<usize>,
}

/// Which templates are looked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Match {
    /// Those with the typed key; one stays when the type it wants can't
    /// be told.
    Key,
    /// Those whose key starts with what is typed, to list: beyond the
    /// typed key's own, only where the type is known to fit.
    Prefix,
}

/// The postfix templates typed before a cursor (`expr.key`).
pub struct Found {
    /// Each that applies, in the provider's order: Tab takes the first,
    /// the popup lists them all.
    pub templates: Vec<Applied>,
    /// The expressions that end at the dot, innermost first.
    pub expressions: Vec<Expression>,
    pub dot: usize,
}

/// A template with the expressions it applies to, which are the ones to
/// choose from when there are several.
pub struct Applied {
    pub postfix: &'static Postfix,
    /// Their places in [`Found::expressions`].
    pub expressions: Vec<usize>,
}

/// An expression a template goes around.
#[derive(Clone, Debug, Default)]
pub struct Expression {
    pub range: Range<usize>,
    /// Its type, where it was asked for and shows.
    pub ty: Option<String>,
    /// `for destructuring`'s names, where it applies.
    pub components: Option<Vec<String>>,
    /// It negated, for the templates that do.
    pub negated: Option<String>,
    /// See [`Operand::declaration`].
    pub declaration: Option<usize>,
}

/// An expression at the dot, its type asked for only once.
struct Asked<'a> {
    operand: Operand,
    text: &'a str,
    /// The one the dot is right after, not one around it.
    innermost: bool,
    ty: OnceCell<Option<String>>,
    components: OnceCell<Option<Vec<String>>>,
}

impl Asked<'_> {
    fn into_expression(self) -> Expression {
        Expression { range: self.operand.range, ty: self.ty.into_inner().flatten(), components: self.components.into_inner().flatten(), negated: None, declaration: self.operand.declaration }
    }
}

/// The templates of `table` typed at `site`, each with the expressions
/// there it applies to: `fits` tells whether its type does, None when
/// that can't be told.
fn applied(site: &Site, table: &'static [Postfix], asked: Vec<Asked>, fits: impl Fn(&Postfix, &Asked) -> Option<bool>) -> Option<Found> {
    let mut templates = Vec::new();
    for postfix in site.templates(table) {
        let (mut sure, mut maybe) = (Vec::new(), Vec::new());
        // IntelliJ's TryStatementPostfixTemplate takes a declaration too.
        let declared = |e: &Asked| e.operand.declaration.is_some() && postfix.action == Action::Surround(Surrounder::TryCatch);
        for (i, e) in asked.iter().enumerate().filter(|(_, e)| !postfix.statement || e.operand.statement == Some(true) || declared(e)) {
            match fits(postfix, e) {
                Some(true) => sure.push(i),
                // An unknown type is most likely some object's.
                None if matches!(postfix.ty, Ty::NotUnit | Ty::With | Ty::NotPrimitive) => sure.push(i),
                None if site.is_key(postfix) => maybe.push(i),
                _ => {}
            }
        }
        let expressions = if sure.is_empty() { maybe } else { sure };
        if !expressions.is_empty() {
            templates.push(Applied { postfix, expressions });
        }
    }
    (!templates.is_empty()).then(|| Found { templates, expressions: asked.into_iter().map(Asked::into_expression).collect(), dot: site.dot })
}

/// The Kotlin postfix templates typed before `cursor` that apply there.
pub fn at_kotlin(text: &str, cursor: usize, matching: Match, code: &Code) -> Option<Found> {
    let site = site(KOTLIN, text, cursor, matching)?;
    let ty = |e: &Asked| {
        // A class's name isn't a value of it.
        let class = |t: &String| t.as_str() == e.text.rsplit('.').next().unwrap_or(e.text) && e.text != "Unit";
        let ask = || if is_int_literal(e.text) { Some("Int".to_owned()) } else { (code.type_of)(e.operand.range.clone()).filter(|t| !class(t)) };
        e.ty.get_or_init(ask).clone()
    };
    applied(&site, KOTLIN, site.expressions(text, site.start, code)?, |p, e| match p.ty {
        Ty::Destructuring => Some(e.components.get_or_init(|| destructuring(ty(e).as_deref(), e.text, code.data_class)).is_some()),
        Ty::Spread if !is_argument(text, e.operand.range.start) => Some(false),
        // `!!x` isn't meant.
        _ if p.key == "not" && e.operand.negated => Some(false),
        _ => {
            // `arrayOf` asks for the type too.
            let known = if p.ty != Ty::Any || p.key == "arrayOf" { ty(e) } else { None };
            kotlin_fits(p.ty, e.text, known.as_deref(), code.iterates)
        }
    })
}

const KOTLIN_PRIMITIVES: &[&str] = &["Boolean", "Byte", "Char", "Short", "Int", "Long", "Float", "Double"];

/// Whether a Kotlin template wanting `ty` applies to `expr` of the type
/// `known`; None when that can't be told.
fn kotlin_fits(ty: Ty, expr: &str, known: Option<&str>, iterates: &dyn Fn(&str) -> Option<bool>) -> Option<bool> {
    let nullable = known.map(|t| t.ends_with('?'));
    let simple = known.map(kotlin_simple);
    match ty {
        Ty::Boolean => simple.map(|t| t == "Boolean" && nullable == Some(false)).or_else(|| (!maybe_boolean(expr)).then_some(false)),
        Ty::AnyBoolean => simple.map(|t| t.trim_end_matches('?') == "Boolean").or_else(|| (!maybe_boolean(expr)).then_some(false)),
        Ty::Nullable => nullable,
        Ty::NotUnit => simple.map(|t| t != "Unit"),
        Ty::With if is_literal(expr) => Some(false),
        Ty::With => simple.map(|t| nullable == Some(false) && t != "Unit" && !KOTLIN_PRIMITIVES.contains(&t)),
        Ty::Spread => simple.map(|t| t.strip_suffix("Array").is_some_and(|e| e.is_empty() || KOTLIN_PRIMITIVES.contains(&e.strip_prefix('U').unwrap_or(e)))),
        Ty::Loop if simple.is_some_and(|t| t.ends_with("Iterator")) => Some(true),
        Ty::Iterated | Ty::Loop if nullable == Some(true) => Some(false),
        Ty::Iterated | Ty::Loop => known.and_then(iterates),
        Ty::Int => Some(known == Some("Int")),
        _ => Some(true),
    }
}

/// `"text"`, `1`, `true`, `{ … }`, `Foo::class`: nothing to be `with`.
fn is_literal(expr: &str) -> bool {
    expr.starts_with(['"', '{', '\'']) || expr.starts_with(|c: char| c.is_ascii_digit()) || matches!(expr, "true" | "false" | "null") || expr.ends_with("::class")
}

/// Whether the expression at `start` is an argument of a call, not
/// spread already.
fn is_argument(text: &str, start: usize) -> bool {
    let b = text.as_bytes();
    if text[..start].trim_end().ends_with('*') {
        return false;
    }
    let mut depth = 0;
    for i in (0..start).rev() {
        match b[i] {
            b')' | b']' | b'}' => depth += 1,
            b'(' if depth == 0 => {
                let before = text[..i].trim_end();
                let word = &before[before.rfind(|c: char| !(c.is_alphanumeric() || c == '_')).map_or(0, |i| i + 1)..];
                return before.ends_with('>') || !word.is_empty() && !matches!(word, "if" | "while" | "for" | "when" | "catch" | "return" | "in");
            }
            b'[' | b'{' | b';' if depth == 0 => return false,
            b'(' | b'[' | b'{' => depth -= 1,
            _ => {}
        }
    }
    false
}

/// The names `for destructuring` gives what iterating a `ty` yields
/// (IntelliJ's `destructuringComponentNamesForIteration`): a map's
/// `key, value`, a pair's `first, second`, a data class's properties.
pub fn destructuring(ty: Option<&str>, expr: &str, data_class: &dyn Fn(&str) -> Option<Vec<String>>) -> Option<Vec<String>> {
    let names = |n: &[&str]| Some(n.iter().map(|s| (*s).to_owned()).collect());
    if expr.ends_with(".withIndex()") {
        return names(&["index", "value"]);
    }
    let ty = ty?.trim();
    if ty.ends_with('?') {
        return None;
    }
    let simple = kotlin_simple(ty);
    if simple.ends_with("Map") {
        return names(&["key", "value"]);
    }
    let containers = ["List", "MutableList", "ArrayList", "Set", "MutableSet", "HashSet", "LinkedHashSet", "Collection", "MutableCollection", "Iterable", "Sequence", "Array", "ArrayDeque"];
    if !containers.contains(&simple) {
        return None;
    }
    let element = first_type_argument(ty)?;
    if element.ends_with('?') {
        return None;
    }
    match kotlin_simple(element) {
        "Pair" => names(&["first", "second"]),
        "Triple" => names(&["first", "second", "third"]),
        "IndexedValue" => names(&["index", "value"]),
        "Entry" | "MutableEntry" => names(&["key", "value"]),
        class => data_class(class).filter(|n| !n.is_empty()),
    }
}

/// `Map.Entry<K, V>` → `Entry`, `kotlin.collections.List<T>` → `List`.
fn kotlin_simple(ty: &str) -> &str {
    let base = ty.split('<').next().unwrap_or(ty).trim();
    base.rsplit('.').next().unwrap_or(base)
}

/// `List<Pair<A, B>>` → `Pair<A, B>` (variance left out).
fn first_type_argument(ty: &str) -> Option<&str> {
    let args = &ty[ty.find('<')? + 1..ty.rfind('>')?];
    let mut depth = 0;
    let end = args
        .char_indices()
        .find(|&(_, c)| {
            match c {
                '<' | '(' => depth += 1,
                '>' | ')' => depth -= 1,
                _ => {}
            }
            c == ',' && depth == 0
        })
        .map_or(args.len(), |(i, _)| i);
    let first = args[..end].trim();
    let first = first.strip_prefix("out ").or_else(|| first.strip_prefix("in ")).unwrap_or(first).trim();
    (!first.is_empty() && first != "*").then_some(first)
}

/// The Java postfix templates typed before `cursor` that apply there
/// (their filter, IntelliJ's `JavaPostfixTemplateExpressionCondition`).
pub fn at_java(text: &str, cursor: usize, matching: Match, code: &Code) -> Option<Found> {
    let site = site(JAVA, text, cursor, matching)?;
    // `new Foo()`: the `new` belongs to it.
    let start = java_start(text, site.start);
    applied(&site, JAVA, site.expressions(text, start, code)?, |p, e| {
        let literal = || literal_type(e.text).filter(|_| e.innermost).map(str::to_owned);
        let known = e.ty.get_or_init(|| literal().or_else(|| (code.type_of)(e.operand.range.clone())));
        match p.ty {
            Ty::Closeable => known.as_deref().and_then(code.closes),
            _ => java_fits(p.ty, e.text, known.as_deref()),
        }
    })
}

/// Where a postfix template is typed: the word after the dot, the
/// expression before it.
struct Site<'a> {
    typed: &'a str,
    start: usize,
    end: usize,
    dot: usize,
    /// The expression is a whole statement, by the code before it.
    statement: bool,
    /// It names a type (`x is Foo`): only one around it is a value.
    class: bool,
    matching: Match,
}

impl Site<'_> {
    fn is_key(&self, p: &Postfix) -> bool {
        p.key.eq_ignore_ascii_case(self.typed)
    }

    /// The templates of `table` the typed word asks for.
    fn templates(&self, table: &'static [Postfix]) -> impl Iterator<Item = &'static Postfix> {
        table.iter().filter(|p| self.is_key(p) || self.matching == Match::Prefix && p.key.starts_with(self.typed))
    }

    /// The expressions that end at the dot, the innermost starting at
    /// `start`; None when nothing goes around what is there.
    fn expressions<'t>(&self, text: &'t str, start: usize, code: &Code) -> Option<Vec<Asked<'t>>> {
        let expr = &text[start..self.end];
        if self.matching == Match::Prefix && expr.bytes().all(|c| c.is_ascii_digit() || c == b'_') {
            // A decimal number on its way: `1.`.
            return None;
        }
        let mut operands = (code.operands)(start..self.end);
        if operands.is_empty() && !self.class {
            operands.push(Operand { range: start..self.end, statement: None, negated: false, declaration: None });
        }
        let asked = |mut operand: Operand| {
            let innermost = operand.range.start == start;
            if innermost && operand.statement.is_none() {
                operand.statement = Some(self.statement);
            }
            Asked { text: &text[operand.range.clone()], innermost, operand, ty: OnceCell::new(), components: OnceCell::new() }
        };
        (!operands.is_empty()).then(|| operands.into_iter().map(asked).collect())
    }
}

/// The word typed before `cursor` and the expression it comes after,
/// where a template of `table` may be typed.
fn site<'a>(table: &'static [Postfix], text: &'a str, cursor: usize, matching: Match) -> Option<Site<'a>> {
    let b = text.as_bytes();
    let mut key = cursor;
    while key > 0 && is_ident(b[key - 1]) {
        key -= 1;
    }
    if key == cursor && matching == Match::Key || key == 0 || b[key - 1] != b'.' {
        return None;
    }
    let typed = &text[key..cursor];
    if !table.iter().any(|p| p.key.eq_ignore_ascii_case(typed) || matching == Match::Prefix && p.key.starts_with(typed)) {
        return None;
    }
    let dot = key - 1;
    let start = expression_start(text, dot)?;
    let line_start = text[..start].rfind('\n').map_or(0, |i| i + 1);
    let line = &text[line_start..start];
    let head = line.trim_start();
    if head.starts_with("//") || head.starts_with('*') || head.starts_with("/*") || line.matches('"').count() % 2 == 1 || head.starts_with("import ") || head.starts_with("package ") {
        return None;
    }
    let end = text[..dot].trim_end().len();
    // `val x: Foo.Bar`: a type's name, not a value.
    let before = text[..start].trim_end();
    let class = text[start..end].starts_with(|c: char| c.is_uppercase()) && !text[start..end].contains('(');
    if class && (before.ends_with(':') && !before.ends_with("::") || text[..start].ends_with('<')) {
        return None;
    }
    let class = class && [" is", " !is", " as", " as?", " instanceof"].iter().any(|k| before.ends_with(k));
    Some(Site { typed, start, end, dot, statement: is_statement(text, start), class, matching })
}

/// Whether what starts at `start` starts a statement: after a line's
/// end (which doesn't leave one open), a `{`, a `;` or a lambda's `->`.
fn is_statement(text: &str, start: usize) -> bool {
    let line_start = text[..start].rfind('\n').map_or(0, |i| i + 1);
    let line = text[line_start..start].trim();
    if line.is_empty() {
        let before = text[..line_start].trim_end();
        return !["=", "(", ",", "[", "&&", "||", "?:", "+", "!"].iter().any(|open| before.ends_with(open));
    }
    if let Some(parameters) = line.strip_suffix("->") {
        return parameters.rfind('{').is_some_and(|i| parameters[i + 1..].chars().all(|c| c.is_alphanumeric() || "_ ,:.()<>?".contains(c)));
    }
    line.ends_with('{') && !line.ends_with("${") || line.ends_with(';')
}

/// The text a Java expression's type is worked out in: `.key` left out,
/// and a statement's `;` put in its place (`x.sout` isn't Java).
pub fn java_text(text: &str, dot: usize, cursor: usize) -> String {
    let rest = &text[cursor..];
    let line_rest = rest.split('\n').next().unwrap_or("");
    let end = if line_rest.trim().is_empty() { ";" } else { "" };
    format!("{}{end}{rest}", &text[..dot])
}

/// `start` taking in a `new ` before it (`new Foo(1)`).
fn java_start(text: &str, start: usize) -> usize {
    let before = text[..start].trim_end_matches(' ');
    match before.strip_suffix("new") {
        Some(rest) if before.len() < start && !rest.ends_with(|c: char| c.is_alphanumeric() || c == '_') => rest.len(),
        _ => start,
    }
}

/// A Java literal's type.
fn literal_type(expr: &str) -> Option<&'static str> {
    if expr.starts_with('"') {
        Some("String")
    } else if expr == "true" || expr == "false" {
        Some("boolean")
    } else if is_int_literal(expr) {
        Some("int")
    } else if expr.starts_with(|c: char| c.is_ascii_digit()) {
        Some(if expr.ends_with(['L', 'l']) { "long" } else if expr.ends_with(['f', 'F']) { "float" } else { "double" })
    } else {
        None
    }
}

const PRIMITIVES: &[&str] = &["boolean", "byte", "char", "short", "int", "long", "float", "double"];

/// The type's class name, without its package and type arguments.
fn simple(ty: &str) -> &str {
    let base = ty.split('<').next().unwrap_or(ty).trim();
    base.rsplit('.').next().unwrap_or(base)
}

/// `int`, `long`, `byte` or their boxes (IntelliJ's `isNumber`).
fn is_number(ty: &str) -> bool {
    matches!(simple(ty), "int" | "long" | "byte" | "Integer" | "Long" | "Byte")
}

fn is_list(ty: &str) -> bool {
    !ty.ends_with("[]") && simple(ty).ends_with("List")
}

fn is_iterable(ty: &str) -> bool {
    let name = simple(ty);
    ty.ends_with("[]") || ["List", "Set", "Collection", "Iterable", "Queue", "Deque", "Stack", "Vector"].iter().any(|k| name.ends_with(k))
}

/// Whether a Java template wanting `ty` applies to `expr`, whose type
/// `known` gives where it shows; None when that can't be told.
fn java_fits(ty: Ty, expr: &str, known: Option<&str>) -> Option<bool> {
    match ty {
        Ty::Any => Some(known != Some("void")),
        Ty::Boolean => known.map(|t| t == "boolean" || simple(t) == "Boolean").or_else(|| (!maybe_boolean(expr)).then_some(false)),
        Ty::NotPrimitive => known.map(|t| !PRIMITIVES.contains(&t) && t != "void"),
        Ty::Iterable => known.map(is_iterable),
        Ty::Indexed => known.map(|t| is_number(t) || t.ends_with("[]") || is_list(t)),
        Ty::Throwable => known.map(|t| ["Exception", "Error", "Throwable"].iter().any(|k| simple(t).ends_with(k))),
        Ty::Str => Some(known.is_some_and(|t| simple(t) == "String")),
        Ty::Array => Some(known.is_some_and(|t| t.ends_with("[]"))),
        Ty::Constructor => Some(is_constructor(expr)),
        Ty::ReferenceArray => Some(known.and_then(|t| t.strip_suffix("[]")).is_some_and(|element| !PRIMITIVES.contains(&element))),
        Ty::Collection => Some(known.is_some_and(|t| !t.ends_with("[]") && is_iterable(t) && simple(t) != "Iterable")),
        Ty::LocalDate => Some(known.is_some_and(|t| simple(t) == "LocalDate")),
        Ty::UtilDate => Some(known.is_some_and(|t| simple(t) == "Date")),
        Ty::Switchable => known.map(|t| !matches!(t, "long" | "float" | "double" | "boolean" | "void")),
        // Kotlin's.
        _ => Some(true),
    }
}

/// `Foo`, `a.b.Foo`, `Foo(1)`: what `new` makes an instance of.
fn is_constructor(expr: &str) -> bool {
    let name = match expr.find('(') {
        Some(open) if expr.ends_with(')') && !expr[open..].contains('.') => &expr[..open],
        Some(_) => return false,
        None => expr,
    };
    let last = name.rsplit('.').next().unwrap_or(name);
    !name.is_empty() && name.split('.').all(|w| !w.is_empty() && w.bytes().all(is_ident)) && last.starts_with(|c: char| c.is_uppercase())
}

/// What a Java collection or array of `ty` holds (`List<Topic>` →
/// `Topic`, `int[]` → `int`); `Object` when it doesn't show.
fn element_type(ty: Option<&str>) -> String {
    let Some(ty) = ty else { return "Object".to_owned() };
    if let Some(inner) = ty.strip_suffix("[]") {
        return inner.to_owned();
    }
    let Some(open) = ty.find('<') else { return "Object".to_owned() };
    let args = &ty[open + 1..ty.rfind('>').unwrap_or(ty.len())];
    let mut depth = 0;
    let first = args.split(|c| {
        match c {
            '<' => depth += 1,
            '>' => depth -= 1,
            _ => {}
        }
        c == ',' && depth == 0
    });
    let first = first.into_iter().next().unwrap_or("").trim();
    let first = first.strip_prefix("? extends ").or_else(|| first.strip_prefix("? super ")).unwrap_or(first);
    if first.is_empty() || first == "?" { "Object".to_owned() } else { first.to_owned() }
}

/// False when `expr` surely isn't a Boolean: a number or string literal.
fn maybe_boolean(expr: &str) -> bool {
    !(expr.starts_with('"') || expr.starts_with(|c: char| c.is_ascii_digit()))
}

/// `42`, `1_000`, `0xFF`: an `Int` literal (not `1L`, `1.5`, `1u`).
fn is_int_literal(expr: &str) -> bool {
    let hex = expr.strip_prefix("0x").or_else(|| expr.strip_prefix("0X"));
    match hex {
        Some(digits) => !digits.is_empty() && digits.chars().all(|c| c.is_ascii_hexdigit() || c == '_'),
        None => expr.starts_with(|c: char| c.is_ascii_digit()) && expr.chars().all(|c| c.is_ascii_digit() || c == '_'),
    }
}

/// The template whose key `typed` is (ignoring case, as the popup's
/// matcher).
#[cfg(test)]
pub fn find(typed: &str) -> Option<&'static Postfix> {
    KOTLIN.iter().find(|p| p.key.eq_ignore_ascii_case(typed))
}

fn is_ident(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_' || c >= 0x80
}

/// The opening bracket of the one closing at `close`.
fn open_of(b: &[u8], close: usize) -> Option<usize> {
    let mut depth = 0i32;
    let mut i = close + 1;
    while i > 0 {
        i -= 1;
        match b[i] {
            b')' | b']' | b'}' => depth += 1,
            b'(' | b'[' | b'{' => {
                depth -= 1;
                if depth == 0 {
                    return Some(i);
                }
            }
            b'"' => i = string_open(b, i)?,
            _ => {}
        }
    }
    None
}

/// The opening quote of the string literal closing at `close`.
fn string_open(b: &[u8], close: usize) -> Option<usize> {
    let mut i = close;
    while i > 0 {
        i -= 1;
        if b[i] == b'"' && (i == 0 || b[i - 1] != b'\\') {
            return Some(i);
        }
        if b[i] == b'\n' {
            return None;
        }
    }
    None
}

/// Where the expression ending at `end` (before `.key`) starts: a chain of
/// names, calls, indexing and lambdas joined by `.` / `?.`, a literal; the
/// innermost such expression ([`Code::operands`] gives those around it).
pub fn expression_start(text: &str, end: usize) -> Option<usize> {
    let b = text.as_bytes();
    // `.key` starting a line of its own.
    let mut i = text[..end].trim_end().len();
    let mut consumed = false;
    loop {
        while text[..i].ends_with("!!") {
            i -= 2;
        }
        if i == 0 {
            break;
        }
        let c = b[i - 1];
        if is_ident(c) {
            while i > 0 && is_ident(b[i - 1]) {
                i -= 1;
            }
        } else if matches!(c, b')' | b']' | b'}') {
            i = open_of(b, i - 1)?;
            // `f(…)`, `a[…]`, `f { … }`, `listOf<Int>()`: the callee goes on.
            let mut j = i;
            if c == b'}' {
                while j > 0 && b[j - 1] == b' ' {
                    j -= 1;
                }
            }
            if j > 0 && b[j - 1] == b'>' {
                let mut depth = 0;
                let mut k = j;
                while k > 0 {
                    k -= 1;
                    match b[k] {
                        b'>' => depth += 1,
                        b'<' => {
                            depth -= 1;
                            if depth == 0 {
                                break;
                            }
                        }
                        b'\n' | b';' | b'=' | b'{' => return None,
                        _ => {}
                    }
                }
                j = k;
            }
            if j > 0 && (is_ident(b[j - 1]) || matches!(b[j - 1], b')' | b']')) {
                i = j;
                consumed = true;
                continue;
            }
        } else if c == b'"' {
            i = string_open(b, i - 1)?;
        } else {
            break;
        }
        consumed = true;
        // A receiver before: `.` / `?.`, the dot maybe starting a line.
        if i > 0 && b[i - 1] == b'.' {
            let mut j = i - 1;
            if j > 0 && b[j - 1] == b'?' {
                j -= 1;
            }
            while j > 0 && b[j - 1].is_ascii_whitespace() {
                j -= 1;
            }
            if j > 0 && (is_ident(b[j - 1]) || matches!(b[j - 1], b')' | b']' | b'}' | b'"' | b'!')) {
                i = j;
                continue;
            }
        }
        break;
    }
    consumed.then_some(i)
}

/// A loop variable's name for iterating `expr`: its last name made
/// singular (`topics` → `topic`), else `item` (IntelliJ suggests from the
/// element type, `item` when none).
pub fn item_name(expr: &str) -> String {
    let last: String = expr.rsplit(|c: char| !(c.is_alphanumeric() || c == '_')).find(|w| !w.is_empty() && !w.starts_with(|c: char| c.is_ascii_digit())).unwrap_or("").to_owned();
    let singular = if let Some(stem) = last.strip_suffix("ies") {
        format!("{stem}y")
    } else if last.ends_with("ses") || last.ends_with("xes") || last.ends_with("ches") || last.ends_with("shes") {
        last[..last.len() - 2].to_owned()
    } else if let Some(stem) = last.strip_suffix('s').filter(|s| s.len() > 1 && !["s", "u", "i", "ew"].iter().any(|e| s.ends_with(e))) {
        stem.to_owned()
    } else {
        String::new()
    };
    if singular.is_empty() || !singular.starts_with(|c: char| c.is_lowercase()) || singular == last { "item".to_owned() } else { singular }
}

/// The live template a postfix template expands to, the expression as
/// its selection.
pub fn template(p: &Postfix, expr: &str, components: Option<&[String]>, ty: Option<&str>) -> Option<Template> {
    let Action::Template(value) = p.action else { return None };
    let var = |name: &'static str, default: String| Var { name: Cow::Borrowed(name), default: Cow::Owned(default), stop: true, copy_of: None, computed: None, skip: false };
    let mut vars = Vec::new();
    // `for ((key, value) in map)`: a variable for each name.
    let mut value = Cow::Borrowed(value);
    // An `Int` goes in an `intArrayOf`.
    if p.key == "arrayOf"
        && let Some(primitive) = ty.filter(|t| KOTLIN_PRIMITIVES.contains(t) || matches!(*t, "UByte" | "UShort" | "UInt" | "ULong"))
    {
        value = Cow::Owned(value.replacen("arrayOf", &format!("{}ArrayOf", primitive.to_lowercase()), 1));
    }
    if value.contains("$COMPONENTS$") {
        let names = components?;
        let list: Vec<String> = (0..names.len()).map(|i| format!("$COMPONENT{i}$")).collect();
        value = Cow::Owned(value.replace("$COMPONENTS$", &list.join(", ")));
        for (i, name) in names.iter().enumerate() {
            vars.push(Var { name: Cow::Owned(format!("COMPONENT{i}")), default: Cow::Owned(name.clone()), stop: true, copy_of: None, computed: None, skip: false });
        }
    }
    if value.contains("$ITERATOR$") {
        vars.push(var("ITERATOR", "iterator".to_owned()));
        vars.push(var("NEXT", "next".to_owned()));
    }
    if value.contains("$I$") {
        vars.push(var("I", "i".to_owned()));
    }
    if value.contains("$INDEX$") {
        vars.push(var("INDEX", "index".to_owned()));
    }
    if value.contains("$NAME$") {
        vars.push(var("NAME", item_name(expr)));
    }
    if value.contains("$CALL$") {
        vars.push(var("CALL", String::new()));
    }
    Some(Template { name: Cow::Borrowed(p.key), description: Cow::Borrowed(p.example), value, vars: Cow::Owned(vars), contexts: Cow::Borrowed(&[]) })
}

/// The live template a Java postfix template expands to, with the
/// classes it names to import; `known` the expression's type where it
/// shows.
pub fn template_java(p: &Postfix, expr: &str, known: Option<&str>, closing: &[(String, String)]) -> Option<(Template, Vec<String>)> {
    let Action::Template(value) = p.action else { return None };
    let mut value = value.to_owned();
    let mut imports = Vec::new();
    match p.key {
        "new" if expr.ends_with(')') => value = "new $SELECTION$$END$".to_owned(),
        "fori" | "forr" => {
            let number = known.is_some_and(is_number);
            let ty = known.filter(|_| number).map_or("int", simple);
            let ty = match ty {
                "Integer" => "int",
                "Long" => "long",
                "Byte" => "byte",
                t => t,
            };
            let length = if known.is_some_and(|t| t.ends_with("[]")) { "$SELECTION$.length" } else { "$SELECTION$.size()" };
            let bound = match (p.key, number) {
                (_, true) => "$SELECTION$".to_owned(),
                ("fori", false) => length.to_owned(),
                _ => format!("{length} - 1"),
            };
            value = value.replace("$TYPE$", ty).replace("$BOUND$", &bound).replace("$SIGN$", if number { ">" } else { ">=" });
        }
        "soutv" => value = value.replace("$COPY$", &expr.replace('\\', "\\\\").replace('"', "\\\"")),
        "opt" => {
            let (class, method) = match known {
                Some("int") => ("OptionalInt", "of"),
                Some("long") => ("OptionalLong", "of"),
                Some("double") => ("OptionalDouble", "of"),
                Some(t) if PRIMITIVES.contains(&t) => ("Optional", "of"),
                _ => ("Optional", "ofNullable"),
            };
            value = value.replace("$OPTIONAL$", &format!("{class}.{method}"));
            imports.push(format!("java.util.{class}"));
        }
        // What closing the resource throws, caught (`closing`: each
        // exception's name and qualified name).
        "twr" => {
            for (name, qualified) in closing {
                value.push_str(&format!(" catch ({name} e) {{\n}}"));
                imports.push(qualified.clone());
            }
        }
        "reqnonnull" => imports.push("java.util.Objects".to_owned()),
        "stream" => imports.push("java.util.Arrays".to_owned()),
        "toLocalDate" => imports.push("java.time.LocalDate".to_owned()),
        "toSet" => imports.push("java.util.HashSet".to_owned()),
        // Each `toList` by what it writes.
        "toList" => imports.push(
            match value.split(['.', '<']).next() {
                Some("Arrays") => "java.util.Arrays",
                Some("List") => "java.util.List",
                _ => "java.util.ArrayList",
            }
            .to_owned(),
        ),
        _ => {}
    }
    let var = |name: &'static str, default: String, stop: bool| Var { name: Cow::Borrowed(name), default: Cow::Owned(default), stop, copy_of: None, computed: None, skip: false };
    let mut vars = Vec::new();
    if value.contains("$TYPE$") {
        // `for`'s element type, `inst`'s class to name.
        if p.key == "for" || p.key == "iter" {
            vars.push(var("TYPE", element_type(known), false));
        } else if p.key == "twr" {
            vars.push(var("TYPE", known.map_or_else(String::new, |t| t.to_owned()), true));
        } else {
            vars.push(var("TYPE", String::new(), true));
        }
    }
    if value.contains("$I$") {
        vars.push(var("I", "i".to_owned(), true));
    }
    if value.contains("$NAME$") {
        // A resource is named after its class: `fileInputStream`.
        let class = known.filter(|_| p.key == "twr").map(simple).filter(|c| !c.is_empty());
        // `getStream()` names it `stream`.
        let got = expr.strip_suffix("()").and_then(|call| call.rsplit('.').next()).and_then(|name| name.strip_prefix("get")).filter(|_| class.is_some()).filter(|rest| rest.starts_with(|c: char| c.is_uppercase()));
        let name = got.or(class).map_or_else(|| item_name(expr), |c| c[..1].to_lowercase() + &c[1..]);
        vars.push(var("NAME", name, true));
    }
    if value.contains("$CALL$") {
        vars.push(var("CALL", String::new(), true));
    }
    let template = Template { name: Cow::Borrowed(p.key), description: Cow::Borrowed(p.example), value: Cow::Owned(value), vars: Cow::Owned(vars), contexts: Cow::Borrowed(&[]) };
    Some((template, imports))
}

/// The text of `expression` that goes in `p`'s template.
pub fn wrapped(p: &Postfix, expression: &Expression, text: &str) -> String {
    let expr = &text[expression.range.clone()];
    if !p.negates() {
        return expr.to_owned();
    }
    let plain = || if needs_parentheses(expr) { format!("!({expr})") } else { format!("!{expr}") };
    expression.negated.clone().unwrap_or_else(plain)
}

/// `(a && b)` → `a && b`: Java's `.if` brings its own parentheses.
pub fn unparenthesized(expr: &str) -> &str {
    let inside = |e: &str| e.ends_with(')') && open_of(e.as_bytes(), e.len() - 1) == Some(0);
    let mut expr = expr;
    while inside(expr) {
        expr = expr[1..expr.len() - 1].trim();
    }
    expr
}

/// Whether `expr` takes parentheses to be negated: `!x`, `!(a && b)`.
fn needs_parentheses(expr: &str) -> bool {
    let mut depth = 0;
    for c in expr.chars() {
        match c {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            ' ' if depth == 0 => return true,
            _ => {}
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What applies to an expression of the type `ty`.
    fn kotlin(text: &str, matching: Match, ty: Option<&str>) -> Option<Found> {
        let data_class = |name: &str| (name == "Topic").then(|| vec!["id".to_owned(), "name".to_owned()]);
        let iterates = |t: &str| Some(["List", "Map", "Set", "String", "Array"].iter().any(|k| kotlin_simple(t).ends_with(k)));
        at_kotlin(text, text.len(), matching, &Code { type_of: &|_| ty.map(str::to_owned), data_class: &data_class, iterates: &iterates, closes: &|_| None, operands: &|_| Vec::new() })
    }

    fn java_at(text: &str, matching: Match, type_of: &dyn Fn(Range<usize>) -> Option<String>) -> Option<Found> {
        at_java(text, text.len(), matching, &Code { type_of, data_class: &|_| None, iterates: &|_| None, closes: &|t| Some(t == "Reader"), operands: &|_| Vec::new() })
    }

    fn keys(found: Option<Found>) -> String {
        found.map(|f| f.templates.iter().map(|t| t.postfix.key).collect::<Vec<_>>().join(" ")).unwrap_or_default()
    }

    fn at(text: &str) -> Option<(&'static Postfix, std::ops::Range<usize>)> {
        kotlin(text, Match::Key, None).map(|f| (f.templates[0].postfix, f.expressions[0].range.clone()))
    }

    /// The keys the popup lists.
    fn listed(text: &str, ty: Option<&str>) -> String {
        keys(kotlin(text, Match::Prefix, ty))
    }

    fn expr(text: &str) -> &str {
        let end = text.rfind('.').unwrap();
        text[expression_start(text, end).unwrap()..end].trim_end()
    }

    #[test]
    fn finds_the_expression_before_the_key() {
        assert_eq!(expr("    user.nn"), "user");
        assert_eq!(expr("    viewModel.feedState.val"), "viewModel.feedState");
        assert_eq!(expr("    repo?.load(1, \"a)\").items!!.for"), "repo?.load(1, \"a)\").items!!");
        assert_eq!(expr("    list.map { it + 1 }.filter { it > 0 }.for"), "list.map { it + 1 }.filter { it > 0 }");
        assert_eq!(expr("    a + b.par"), "b");
        assert_eq!(expr("    listOf<Int>(1).sout"), "listOf<Int>(1)");
        assert_eq!(expr("    flow\n        .map { it }\n        .val"), "flow\n        .map { it }");
        assert_eq!(expr("    \"text\".sout"), "\"text\"");
        assert_eq!(expression_start("    .nn", 4), None);
    }

    #[test]
    fn applies_where_the_template_fits() {
        fn at_end(text: &str) -> Option<(&str, &str)> {
            at(text).map(|(p, range)| (p.key, &text[range]))
        }
        assert_eq!(at_end("    user.nn"), Some(("nn", "user")));
        assert_eq!(at_end("    val a = user.nn"), None, "a statement template inside an expression");
        assert_eq!(at_end("    val a = user.par"), Some(("par", "user")));
        assert_eq!(at_end("    10.if"), None, "not a Boolean");
        assert_eq!(at_end("    // user.nn"), None);
        assert_eq!(at_end("    user.n"), None);
        assert_eq!(at_end("    items\n        .filter { it.ok }\n        .for"), Some(("for", "items\n        .filter { it.ok }")));
    }

    #[test]
    fn number_loops_for_an_int() {
        let example = |text: &str, ty: Option<&str>| kotlin(text, Match::Key, ty).map(|f| f.templates[0].postfix.example);
        assert_eq!(example("    42.fori", None), Some("for (i in 0 until number)"));
        assert_eq!(example("    count.forr", Some("Int")), Some("for (i in number downTo 0)"));
        assert_eq!(example("    topics.fori", Some("List<Topic>")), Some("for ((index, name) in expr.withIndex())"));
        assert_eq!(example("    topics.fori", None), Some("for ((index, name) in expr.withIndex())"));
        assert_eq!(example("    42.for", None), None, "an Int isn't iterated");
        assert_eq!(example("    1L.fori", Some("Long")), None);
        let int = KOTLIN.iter().find(|p| p.ty == Ty::Int).unwrap();
        let template = template(int, "42", None, None).unwrap();
        assert_eq!(template.vars[0].default, "i");
    }

    #[test]
    fn when_and_try_surround_the_expression() {
        fn action(text: &str) -> Option<Action> {
            at(text).map(|(p, _)| p.action)
        }
        assert_eq!(action("    val r = direction.when"), Some(Action::Surround(Surrounder::When)));
        assert_eq!(action("    load(1).try"), Some(Action::Surround(Surrounder::TryCatchExpression)));
        assert_eq!(action("    val r = load(1).try"), None, "try only as a statement");
        let itor = template(find("itor").unwrap(), "list", None, None).unwrap();
        assert_eq!(itor.vars.iter().map(|v| v.default.as_ref()).collect::<Vec<_>>(), ["iterator", "next"]);
    }

    #[test]
    fn names_the_loop_variable() {
        assert_eq!(item_name("viewModel.topics"), "topic");
        assert_eq!(item_name("categories"), "category");
        assert_eq!(item_name("boxes"), "box");
        assert_eq!(item_name("load()"), "item");
        assert_eq!(item_name("news"), "item");
    }

    fn java(text: &str, ty: Option<&str>) -> Option<(&'static str, String)> {
        let ty = ty.map(str::to_owned);
        java_at(text, Match::Key, &|_| ty.clone()).map(|f| {
            let (p, e) = (f.templates[0].postfix, &f.expressions[0]);
            let (template, _) = template_java(p, &text[e.range.clone()], e.ty.as_deref(), &[]).unwrap_or_else(|| (Template { name: Cow::Borrowed(""), description: Cow::Borrowed(""), value: Cow::Borrowed(""), vars: Cow::Owned(Vec::new()), contexts: Cow::Borrowed(&[]) }, Vec::new()));
            (p.key, template.value.into_owned())
        })
    }

    #[test]
    fn java_templates_wrap_the_expression() {
        assert_eq!(java("        user.sout", None).unwrap().1, "System.out.println($SELECTION$);$END$");
        assert_eq!(java("        int a = user.sout", None), None, "sout as a statement only");
        assert_eq!(java("        user.nn", Some("User")).unwrap().1, "if ($SELECTION$ != null) {\n$END$\n}");
        assert_eq!(java("        count.nn", Some("int")), None, "a primitive is never null");
        assert_eq!(java("        a == b.else", None), None, "the innermost expression, `b`, isn't a statement");
        assert_eq!(java("        ok.else", Some("boolean")).unwrap().1, "if ($SELECTION$) {\n$END$\n}");
        assert_eq!(java("        name.if", Some("String")), None, "not a boolean");
        assert_eq!(java("        x.soutv", None).unwrap().1, "System.out.println(\"x = \" + $SELECTION$);$END$");
        assert_eq!(java("        return \"%d\".format", None).map(|j| j.0), Some("format"));
        assert_eq!(java("        String s = \"%d\".format", None).unwrap().1, "String.format($SELECTION$, $END$)");
    }

    #[test]
    fn java_loops_follow_the_type() {
        let fori = |ty| java("        items.fori", Some(ty)).unwrap().1;
        assert_eq!(fori("int[]"), "for (int $I$ = 0; $I$ < $SELECTION$.length; $I$++) {\n$END$\n}");
        assert_eq!(fori("List<String>"), "for (int $I$ = 0; $I$ < $SELECTION$.size(); $I$++) {\n$END$\n}");
        assert_eq!(fori("long"), "for (long $I$ = 0; $I$ < $SELECTION$; $I$++) {\n$END$\n}");
        assert_eq!(java("        items.forr", Some("int[]")).unwrap().1, "for (int $I$ = $SELECTION$.length - 1; $I$ >= 0; $I$--) {\n$END$\n}");
        assert_eq!(java("        10.forr", None).unwrap().1, "for (int $I$ = $SELECTION$; $I$ > 0; $I$--) {\n$END$\n}");
        assert_eq!(java("        name.fori", Some("String")), None);
        assert_eq!(java("        name.for", Some("String")), None);
        let f = java_at("        topics.for", Match::Key, &|_| Some("List<? extends Topic>".to_owned())).unwrap();
        let (template, _) = template_java(f.templates[0].postfix, "topics", f.expressions[0].ty.as_deref(), &[]).unwrap();
        assert_eq!(template.vars.iter().map(|v| v.default.as_ref()).collect::<Vec<_>>(), ["Topic", "topic"]);
        assert_eq!(element_type(Some("Map<String, List<Integer>>")), "String");
        assert_eq!(element_type(Some("int[][]")), "int[]");
        assert_eq!(element_type(None), "Object");
    }

    #[test]
    fn java_new_opt_and_imports() {
        assert_eq!(java("        Foo.new", None).unwrap().1, "new $SELECTION$($END$)");
        assert_eq!(java("        Foo(1, 2).new", None).unwrap().1, "new $SELECTION$$END$");
        assert_eq!(java("        foo.new", None), None, "not a class");
        assert_eq!(java("        x = new Foo().par", None).unwrap().1, "($SELECTION$)$END$");
        let f = java_at("        x = new Foo().par", Match::Key, &|_| None).unwrap();
        assert_eq!((f.templates[0].postfix.key, &"        x = new Foo().par"[f.expressions[0].range.clone()]), ("par", "new Foo()"));
        let (template, imports) = template_java(java_find("opt"), "count", Some("int"), &[]).unwrap();
        assert_eq!((template.value.as_ref(), imports), ("OptionalInt.of($SELECTION$)$END$", vec!["java.util.OptionalInt".to_owned()]));
        let (template, imports) = template_java(java_find("opt"), "user", Some("User"), &[]).unwrap();
        assert_eq!((template.value.as_ref(), imports), ("Optional.ofNullable($SELECTION$)$END$", vec!["java.util.Optional".to_owned()]));
        assert_eq!(java("        x = items.stream", Some("int[]")).unwrap().0, "stream");
        assert_eq!(java("        x = items.stream", Some("List<String>")), None, "Arrays.stream takes an array");
        assert_eq!(java("        e.throw", Some("IOException")).unwrap().0, "throw");
        assert_eq!(java("        e.throw", Some("String")), None);
        assert_eq!(java_text("    x.sout\n}", 5, 10), "    x;\n}");
        assert_eq!(java_text("    f(x.par)", 7, 11), "    f(x)");
    }

    fn java_find(key: &str) -> &'static Postfix {
        JAVA.iter().find(|p| p.key == key).unwrap()
    }

    #[test]
    fn destructures_what_is_iterated() {
        let topic = |name: &str| (name == "Topic").then(|| vec!["id".to_owned(), "name".to_owned()]);
        let names = |ty: &str| destructuring(Some(ty), "x", &topic).map(|n| n.join(", "));
        assert_eq!(names("Map<String, Int>").as_deref(), Some("key, value"));
        assert_eq!(names("MutableMap<String, List<Int>>").as_deref(), Some("key, value"));
        assert_eq!(names("List<Pair<String, Int>>").as_deref(), Some("first, second"));
        assert_eq!(names("Set<Triple<A, B, C>>").as_deref(), Some("first, second, third"));
        assert_eq!(names("Iterable<IndexedValue<String>>").as_deref(), Some("index, value"));
        assert_eq!(names("Set<Map.Entry<String, Int>>").as_deref(), Some("key, value"));
        assert_eq!(names("kotlin.collections.List<out Topic>").as_deref(), Some("id, name"));
        assert_eq!(names("List<String>"), None);
        assert_eq!(names("Map<String, Int>?"), None, "a nullable map isn't iterated");
        assert_eq!(names("List<Topic?>"), None);
        assert_eq!(names("Topic"), None, "a data class alone isn't iterated");
        assert_eq!(destructuring(None, "names.withIndex()", &topic).unwrap(), ["index", "value"]);
    }

    #[test]
    fn for_destructuring_comes_before_for() {
        let found = kotlin("    scores.for", Match::Key, Some("Map<String, Int>")).unwrap();
        assert_eq!(found.templates.iter().map(|t| t.postfix.example).collect::<Vec<_>>(), ["for ((key, value) in expr) {}", "for (item in expr) {}"]);
        assert_eq!(found.expressions[0].components.as_deref(), Some(&["key".to_owned(), "value".to_owned()][..]));
        let template = template(found.templates[0].postfix, "scores", found.expressions[0].components.as_deref(), None).unwrap();
        assert_eq!(template.value, "for (($COMPONENT0$, $COMPONENT1$) in $SELECTION$) {\n$END$\n}");
        assert_eq!(template.vars.iter().map(|v| v.default.as_ref()).collect::<Vec<_>>(), ["key", "value"]);
        let plain = kotlin("    names.for", Match::Key, Some("List<String>")).unwrap();
        assert_eq!(plain.templates.len(), 1);
        assert_eq!(plain.expressions[0].components, None);
    }

    #[test]
    fn the_popup_lists_by_prefix_and_type() {
        assert_eq!(listed("    user.n", Some("User?")), "notnull nn null");
        assert_eq!(listed("    user.n", Some("User")), "");
        assert_eq!(listed("    user.n", None), "", "listed only when known");
        assert_eq!(listed("    user.nn", None), "nn", "typed in full it may apply");
        assert_eq!(listed("    ok.n", Some("Boolean")), "not");
        assert_eq!(listed("    topics.fo", Some("List<Topic>")), "for for forr fori");
        assert_eq!(listed("    names.fo", Some("List<String>")), "for forr fori");
        assert_eq!(listed("    count.f", Some("Int")), "fori forr");
        assert_eq!(listed("    names.iterator().f", Some("Iterator<String>")), "for");
        assert_eq!(listed("    user.", Some("User")), "par sout with return listOf setOf arrayOf sequenceOf try when val var arg");
        assert_eq!(listed("    val a = user.", Some("User")), "par listOf setOf arrayOf sequenceOf when val var");
        assert_eq!(listed("    save().s", Some("Unit")), "setOf sequenceOf");
        assert_eq!(listed("    \"a\".w", Some("String")), "when");
        assert_eq!(listed("    1.", None), "", "a decimal number");
        assert_eq!(listed("    f(names.sp", Some("Array<String>")), "spread");
        assert_eq!(listed("    f(*names.sp", Some("Array<String>")), "");
        assert_eq!(listed("    f(names.sp", Some("List<String>")), "");
        assert_eq!(listed("    names.sp", Some("Array<String>")), "");
        assert_eq!(listed("import foo.", None), "");
        assert_eq!(listed("    val s: FeedState.", None), "");
        assert_eq!(listed("    Color.w", Some("Color")), "with when", "a class or an object");
    }

    #[test]
    fn statements_start_in_lambdas_too() {
        let sout = |text: &str| listed(&format!("{text}it.so"), Some("Topic")) == "sout";
        assert!(sout("    topics.forEach { "));
        assert!(sout("    topics.forEach { it -> "));
        assert!(sout("    topics.forEachIndexed { i, (a, b) ->\n        "));
        assert!(sout("    a(); "));
        assert!(!sout("    val x =\n        "));
        assert!(!sout("    show(\n        "));
        assert!(!sout("    show(a,\n        "));
        assert!(!sout("        is Foo -> "));
        assert!(!sout("    \"${"));
    }

    #[test]
    fn known_types_rule_templates_out() {
        let expands = |text: &str, ty: &str| kotlin(text, Match::Key, Some(ty)).is_some();
        assert!(!expands("    user.if", "User"));
        assert!(expands("    ok.if", "Boolean?"));
        assert!(!expands("    ok.while", "Boolean?"));
        assert!(!expands("    user.nn", "User"));
        assert!(!expands("    user.for", "User"));
        assert!(!expands("    names.for", "List<String>?"));
        assert!(!expands("    count.with", "Int"));
        let array = template(find("arrayOf").unwrap(), "count", None, Some("Int")).unwrap();
        assert_eq!(array.value, "intArrayOf($SELECTION$)$END$");
        let array = template(find("arrayOf").unwrap(), "user", None, Some("User")).unwrap();
        assert_eq!(array.value, "arrayOf($SELECTION$)$END$");
    }

    #[test]
    fn java_lists_by_prefix_and_type() {
        let listed = |text: &str, ty: Option<&str>| keys(java_at(text, Match::Prefix, &|_| ty.map(str::to_owned)));
        assert_eq!(listed("        user.n", Some("User")), "nn notnull null");
        assert_eq!(listed("        items.f", Some("List<String>")), "field for fori forr");
        assert_eq!(listed("        count.f", Some("int")), "field fori forr");
        assert_eq!(listed("        user.f", None), "field");
        assert_eq!(listed("        String s = user.s", Some("User")), "");
    }

    #[test]
    fn java_converts_and_closes() {
        let listed = |ty: &str| keys(java_at("        x.t", Match::Prefix, &|_| Some(ty.to_owned())));
        assert_eq!(listed("String[]"), "toList toList try");
        assert_eq!(listed("int[]"), "try");
        assert_eq!(listed("List<String>"), "toList toSet try");
        assert_eq!(listed("Date"), "toLocalDate try");
        assert_eq!(listed("LocalDate"), "toSqlDate try");
        assert_eq!(listed("Reader"), "try twr");
        assert_eq!(java("        open().twr", Some("Reader")).map(|(_, v)| v), Some("try ($TYPE$ $NAME$ = $SELECTION$) {\n$END$\n}".to_owned()));
        assert_eq!(java("        kind.switch", Some("Kind")).map(|(k, _)| k), Some("switch"));
        assert_eq!(java("        total.switch", Some("double")), None);
        assert_eq!(java("        o.castvar", Some("Object")).map(|(k, _)| k), Some("castvar"));
    }

    #[test]
    fn keys_match_ignoring_case() {
        assert_eq!(find("nn").unwrap().example, "if (expr != null) {}");
        assert_eq!(find("listof").unwrap().key, "listOf");
        assert!(find("n").is_none());
        assert_eq!(template(KOTLIN.iter().find(|p| p.key == "for" && p.ty == Ty::Loop).unwrap(), "topics", None, None).unwrap().vars[0].default, "topic");
        assert!(template(find("val").unwrap(), "x", None, None).is_none());
    }
}
#[cfg(test)]
mod java_types {
    use crate::index::lang::Lang;

    /// What the Java templates ask of the code: a parameter as a whole
    /// statement (`items.for`), an array's `length` (`.var`).
    #[test]
    fn types_what_java_templates_wrap() {
        let text = "class Main {\n    void run(List<String> items, int[] counts) {\n        items;\n        counts.length;\n    }\n}\n";
        let ty = |what: &str| {
            let at = text.find(&format!("{what};")).unwrap();
            crate::index::types::type_of(Lang::Java, text, at..at + what.len(), &|_| Vec::new()).map(|t| t.ty)
        };
        assert_eq!(ty("items"), Some("List<String>".to_owned()));
        assert_eq!(ty("counts.length"), Some("int".to_owned()));
        let at = text.find("counts.length").unwrap();
        let (mut extraction, _) = crate::index::introduce::extraction(Lang::Java, text, at..at + 13).unwrap();
        extraction.java_type.get_or_insert("int".into());
        let done = crate::domain::introduce_variable::introduce(crate::domain::imports::ImportStyle::Java, text, &extraction, false, "length", false, true).unwrap();
        assert_eq!(done.text, "int length = counts.length;");
    }
}
