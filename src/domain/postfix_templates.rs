//! Postfix completion (IntelliJ's `KotlinPostfixTemplateProvider` and
//! `JavaPostfixTemplateProvider`):
//! `expr.key` becomes a template around the expression (`user.nn` →
//! `if (user != null) { | }`), by Tab or from the completion popup, which
//! lists a template when the typed word is its key
//! (`PostfixTemplatesCompletionProvider`'s exact prefix matcher).

use std::borrow::Cow;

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
}

/// The type a template wants of the expression (`ExpressionTypeFilter`),
/// as far as it shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ty {
    Any,
    Boolean,
    /// An `Int`: the number loops.
    Int,
    /// Anything but an `Int` (what is iterated).
    NotInt,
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
    t("if", "if (expr) {}", "if ($SELECTION$) {\n$END$\n}", true, Ty::Boolean),
    t("else", "if (!expr) {}", "if (!$SELECTION$) {\n$END$\n}", true, Ty::Boolean),
    t("par", "(expr)", "($SELECTION$)$END$", false, Ty::Any),
    t("assert", "assert(expr)", "assert($SELECTION$)$END$", true, Ty::Boolean),
    t("sout", "println(expr)", "println($SELECTION$)$END$", true, Ty::Any),
    t("with", "with(expr) {}", "with($SELECTION$) {\n$END$\n}", true, Ty::Any),
    t("while", "while(expr) {}", "while($SELECTION$) {\n$END$\n}", true, Ty::Boolean),
    t("return", "return expr", "return $SELECTION$$END$", true, Ty::Any),
    t("spread", "*expr", "*$SELECTION$$END$", false, Ty::Any),
    t("for", "for ((key, value) in expr) {}", "for (($COMPONENTS$) in $SELECTION$) {\n$END$\n}", true, Ty::Destructuring),
    t("for", "for (item in expr) {}", "for ($NAME$ in $SELECTION$) {\n$END$\n}", true, Ty::NotInt),
    t("iter", "for (item in expr) {}", "for ($NAME$ in $SELECTION$) {\n$END$\n}", true, Ty::NotInt),
    t(
        "itor",
        "val iterator = expr.iterator(); while (iterator.hasNext()) { val next = iterator.next() }",
        "val $ITERATOR$ = $SELECTION$.iterator()\nwhile ($ITERATOR$.hasNext()) {\nval $NEXT$ = $ITERATOR$.next()\n$END$\n}",
        true,
        Ty::NotInt,
    ),
    t("forr", "for (item in expr.reversed())", "for ($NAME$ in $SELECTION$.reversed()) {\n$END$\n}", true, Ty::NotInt),
    t("fori", "for ((index, name) in expr.withIndex())", "for (($INDEX$, $NAME$) in $SELECTION$.withIndex()) {\n$END$\n}", true, Ty::NotInt),
    t("fori", "for (i in 0 until number)", "for ($I$ in 0 until $SELECTION$) {\n$END$\n}", true, Ty::Int),
    t("forr", "for (i in number downTo 0)", "for ($I$ in $SELECTION$ downTo 0) {\n$END$\n}", true, Ty::Int),
    t("listOf", "listOf(expr)", "listOf($SELECTION$)$END$", false, Ty::Any),
    t("setOf", "setOf(expr)", "setOf($SELECTION$)$END$", false, Ty::Any),
    t("arrayOf", "arrayOf(expr)", "arrayOf($SELECTION$)$END$", false, Ty::Any),
    t("sequenceOf", "sequenceOf(expr)", "sequenceOf($SELECTION$)$END$", false, Ty::Any),
    t("unless", "if (!expr) {}", "if (!$SELECTION$) {\n$END$\n}", true, Ty::Boolean),
    t("notnull", "if (expr != null) {}", "if ($SELECTION$ != null) {\n$END$\n}", true, Ty::Any),
    t("nn", "if (expr != null) {}", "if ($SELECTION$ != null) {\n$END$\n}", true, Ty::Any),
    t("null", "if (expr == null) {}", "if ($SELECTION$ == null) {\n$END$\n}", true, Ty::Any),
    s("try", "try { code } catch (e: Exception) { }", Surrounder::TryCatchExpression, true),
    s("when", "when (expr)", Surrounder::When, false),
    t("not", "!expr", "!$SELECTION$$END$", false, Ty::Boolean),
    Postfix { key: "val", example: "val name = expression", action: Action::Introduce(false), statement: false, ty: Ty::Any },
    Postfix { key: "var", example: "var name = expression", action: Action::Introduce(true), statement: false, ty: Ty::Any },
    t("arg", "functionCall(expr)", "$CALL$($SELECTION$$END$)", false, Ty::Any),
];

/// IntelliJ's Java postfix templates (`JavaPostfixTemplateProvider`), in
/// the popup's (alphabetical) order. Not here: `field`, `try`, `switch`,
/// `iop` and the collection / date conversions.
pub const JAVA: &[Postfix] = &[
    t("arg", "functionCall(expr)", "$CALL$($SELECTION$$END$)", false, Ty::Any),
    t("assert", "assert expr", "assert $SELECTION$;$END$", true, Ty::Boolean),
    s("cast", "((SomeType) expr)", Surrounder::Cast, false),
    t("else", "if (!expr)", "if (!$SELECTION$) {\n$END$\n}", true, Ty::Boolean),
    t("for", "for (T item : expr)", "for ($TYPE$ $NAME$ : $SELECTION$) {\n$END$\n}", true, Ty::Iterable),
    t("format", "String.format(expr)", "String.format($SELECTION$, $END$)", false, Ty::Str),
    t("fori", "for (int i = 0; i < expr.length; i++)", "for ($TYPE$ $I$ = 0; $I$ < $BOUND$; $I$++) {\n$END$\n}", true, Ty::Indexed),
    t("forr", "for (int i = expr.length-1; i >= 0; i--)", "for ($TYPE$ $I$ = $BOUND$; $I$ $SIGN$ 0; $I$--) {\n$END$\n}", true, Ty::Indexed),
    t("if", "if (expr)", "if ($SELECTION$) {\n$END$\n}", true, Ty::Boolean),
    t("inst", "expr instanceof Type ? ((Type) expr). : null", "$SELECTION$ instanceof $TYPE$ ? (($TYPE$) $SELECTION$)$END$ : null;", false, Ty::NotPrimitive),
    t("instanceof", "expr instanceof Type ? ((Type) expr). : null", "$SELECTION$ instanceof $TYPE$ ? (($TYPE$) $SELECTION$)$END$ : null;", false, Ty::NotPrimitive),
    t("iter", "for (T item : expr)", "for ($TYPE$ $NAME$ : $SELECTION$) {\n$END$\n}", true, Ty::Iterable),
    t("lambda", "() -> expr", "() -> $SELECTION$$END$", false, Ty::Any),
    t("new", "new T()", "new $SELECTION$($END$)", false, Ty::Constructor),
    t("nn", "if (expr != null)", "if ($SELECTION$ != null) {\n$END$\n}", true, Ty::NotPrimitive),
    t("not", "!expr", "!$SELECTION$$END$", false, Ty::Boolean),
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
    t("synchronized", "synchronized (expr)", "synchronized ($SELECTION$) {\n$END$\n}", true, Ty::NotPrimitive),
    t("throw", "throw expr", "throw $SELECTION$;$END$", true, Ty::Throwable),
    Postfix { key: "var", example: "T name = expr", action: Action::Introduce(false), statement: false, ty: Ty::Any },
    t("while", "while (expr)", "while ($SELECTION$) {\n$END$\n}", true, Ty::Boolean),
];

/// The postfix template typed before `cursor` (`expr.key`) that applies
/// there: with the expression's range and the dot.
#[cfg(test)]
pub fn at(text: &str, cursor: usize) -> Option<(&'static Postfix, std::ops::Range<usize>, usize)> {
    at_typed(text, cursor, &|_| false)
}

/// [`at`], `is_int` telling whether the expression at a range is an
/// `Int` (beyond an integer literal).
#[cfg(test)]
pub fn at_typed(text: &str, cursor: usize, is_int: &dyn Fn(std::ops::Range<usize>) -> bool) -> Option<(&'static Postfix, std::ops::Range<usize>, usize)> {
    let found = at_kotlin(text, cursor, &|r| is_int(r).then(|| "Int".to_owned()), &|_| None)?;
    Some((found.templates[0], found.range, found.dot))
}

/// The Kotlin postfix templates typed before `cursor` (`expr.key`).
pub struct Found {
    /// Each that applies, in the provider's order: Tab takes the first,
    /// the popup lists them all.
    pub templates: Vec<&'static Postfix>,
    /// The expression.
    pub range: std::ops::Range<usize>,
    pub dot: usize,
    /// `for destructuring`'s names, where it applies.
    pub components: Option<Vec<String>>,
}

/// The Kotlin postfix templates typed before `cursor` that apply there;
/// `type_of` giving the expression's type at a range where known,
/// `data_class` a data class's visible properties.
pub fn at_kotlin(
    text: &str,
    cursor: usize,
    type_of: &dyn Fn(std::ops::Range<usize>) -> Option<String>,
    data_class: &dyn Fn(&str) -> Option<Vec<String>>,
) -> Option<Found> {
    let (typed, start, end, dot) = site(KOTLIN, text, cursor)?;
    let expr = &text[start..end];
    let ty = std::cell::OnceCell::new();
    let ty = || ty.get_or_init(|| if is_int_literal(expr) { Some("Int".to_owned()) } else { type_of(start..end) }).as_deref();
    let int = || ty() == Some("Int");
    let components = std::cell::OnceCell::new();
    let components = || components.get_or_init(|| destructuring(ty(), expr, data_class)).clone();
    let templates: Vec<&'static Postfix> = KOTLIN
        .iter()
        .filter(|p| p.key.eq_ignore_ascii_case(typed))
        .filter(|p| match p.ty {
            Ty::Boolean => maybe_boolean(expr),
            Ty::Int => int(),
            Ty::NotInt => !int(),
            Ty::Destructuring => components().is_some(),
            _ => true,
        })
        .collect();
    if templates.is_empty() {
        return None;
    }
    let components = templates.iter().any(|p| p.ty == Ty::Destructuring).then(components).flatten();
    Some(Found { templates, range: start..end, dot, components })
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

/// The Java postfix template typed before `cursor`, as [`at_typed`];
/// `type_of` giving the expression's type at a range where known (its
/// filter, IntelliJ's `JavaPostfixTemplateExpressionCondition`).
pub fn at_java(text: &str, cursor: usize, type_of: &dyn Fn(std::ops::Range<usize>) -> Option<String>) -> Option<(&'static Postfix, std::ops::Range<usize>, usize, Option<String>)> {
    let (typed, start, end, dot) = site(JAVA, text, cursor)?;
    // `new Foo()`: the `new` belongs to it.
    let start = java_start(text, start);
    let expr = &text[start..end];
    let known = std::cell::OnceCell::new();
    let known = || known.get_or_init(|| literal_type(expr).map(str::to_owned).or_else(|| type_of(start..end))).as_deref();
    let p = JAVA.iter().filter(|p| p.key.eq_ignore_ascii_case(typed)).find(|p| java_fits(p.ty, expr, known))?;
    Some((p, start..end, dot, known().map(str::to_owned)))
}

/// The typed key, the expression's start and end, and the dot, where a
/// template of `table` is typed before `cursor`.
fn site<'a>(table: &'static [Postfix], text: &'a str, cursor: usize) -> Option<(&'a str, usize, usize, usize)> {
    let b = text.as_bytes();
    let mut key = cursor;
    while key > 0 && is_ident(b[key - 1]) {
        key -= 1;
    }
    if key == cursor || key == 0 || b[key - 1] != b'.' {
        return None;
    }
    let typed = &text[key..cursor];
    let first = table.iter().find(|p| p.key.eq_ignore_ascii_case(typed))?;
    let dot = key - 1;
    let start = expression_start(text, dot)?;
    let line_start = text[..start].rfind('\n').map_or(0, |i| i + 1);
    let line = &text[line_start..start];
    if line.trim_start().starts_with("//") || line.trim_start().starts_with('*') || line.matches('"').count() % 2 == 1 {
        return None;
    }
    if first.statement && !line.trim().is_empty() {
        return None;
    }
    let end = text[..dot].trim_end().len();
    Some((typed, start, end, dot))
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
/// `known` gives where it shows: an unknown type passes, except where
/// only a known one tells (`format`, `stream`).
fn java_fits<'a>(ty: Ty, expr: &str, known: impl Fn() -> Option<&'a str>) -> bool {
    match ty {
        Ty::Any => known() != Some("void"),
        Ty::Boolean => known().map_or(maybe_boolean(expr), |t| t == "boolean" || simple(t) == "Boolean"),
        Ty::NotPrimitive => known().is_none_or(|t| !PRIMITIVES.contains(&t) && t != "void"),
        Ty::Iterable => known().is_none_or(is_iterable),
        Ty::Indexed => known().is_none_or(|t| is_number(t) || t.ends_with("[]") || is_list(t)),
        Ty::Throwable => known().is_none_or(|t| ["Exception", "Error", "Throwable"].iter().any(|k| simple(t).ends_with(k))),
        Ty::Str => known().is_some_and(|t| simple(t) == "String"),
        Ty::Array => known().is_some_and(|t| t.ends_with("[]")),
        Ty::Constructor => is_constructor(expr),
        Ty::Int | Ty::NotInt | Ty::Destructuring => true,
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
/// innermost such expression (IntelliJ offers the enclosing ones too).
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
pub fn template(p: &Postfix, expr: &str, components: Option<&[String]>) -> Option<Template> {
    let Action::Template(value) = p.action else { return None };
    let value = if p.key == "not" && needs_parentheses(expr) { "!($SELECTION$)$END$" } else { value };
    let var = |name: &'static str, default: String| Var { name: Cow::Borrowed(name), default: Cow::Owned(default), stop: true, copy_of: None, computed: None, skip: false };
    let mut vars = Vec::new();
    // `for ((key, value) in map)`: a variable for each name.
    let mut value = Cow::Borrowed(value);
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
pub fn template_java(p: &Postfix, expr: &str, known: Option<&str>) -> Option<(Template, Vec<String>)> {
    let Action::Template(value) = p.action else { return None };
    let mut value = value.to_owned();
    let mut imports = Vec::new();
    if needs_parentheses(expr) {
        value = value.replace("!$SELECTION$", "!($SELECTION$)");
    }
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
        "reqnonnull" => imports.push("java.util.Objects".to_owned()),
        "stream" => imports.push("java.util.Arrays".to_owned()),
        _ => {}
    }
    let var = |name: &'static str, default: String, stop: bool| Var { name: Cow::Borrowed(name), default: Cow::Owned(default), stop, copy_of: None, computed: None, skip: false };
    let mut vars = Vec::new();
    if value.contains("$TYPE$") {
        // `for`'s element type, `inst`'s class to name.
        if p.key == "for" || p.key == "iter" {
            vars.push(var("TYPE", element_type(known), false));
        } else {
            vars.push(var("TYPE", String::new(), true));
        }
    }
    if value.contains("$I$") {
        vars.push(var("I", "i".to_owned(), true));
    }
    if value.contains("$NAME$") {
        vars.push(var("NAME", item_name(expr), true));
    }
    if value.contains("$CALL$") {
        vars.push(var("CALL", String::new(), true));
    }
    let template = Template { name: Cow::Borrowed(p.key), description: Cow::Borrowed(p.example), value: Cow::Owned(value), vars: Cow::Owned(vars), contexts: Cow::Borrowed(&[]) };
    Some((template, imports))
}

/// Whether `expr` takes parentheses to be negated by `.not`: `!x`,
/// `!(a && b)`.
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
            at(text, text.len()).map(|(p, range, _)| (p.key, &text[range]))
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
        fn key_and_example(text: &str, int: bool) -> Option<(&'static str, &'static str)> {
            at_typed(text, text.len(), &|_| int).map(|(p, _, _)| (p.key, p.example))
        }
        assert_eq!(key_and_example("    42.fori", false), Some(("fori", "for (i in 0 until number)")));
        assert_eq!(key_and_example("    count.forr", true), Some(("forr", "for (i in number downTo 0)")));
        assert_eq!(key_and_example("    topics.fori", false), Some(("fori", "for ((index, name) in expr.withIndex())")));
        assert_eq!(key_and_example("    42.for", false), None, "an Int isn't iterated");
        assert_eq!(key_and_example("    1L.fori", false).unwrap().1, "for ((index, name) in expr.withIndex())");
        let int = KOTLIN.iter().find(|p| p.ty == Ty::Int).unwrap();
        let template = template(int, "42", None).unwrap();
        assert_eq!(template.vars[0].default, "i");
    }

    #[test]
    fn when_and_try_surround_the_expression() {
        fn action(text: &str) -> Option<Action> {
            at(text, text.len()).map(|(p, _, _)| p.action)
        }
        assert_eq!(action("    val r = direction.when"), Some(Action::Surround(Surrounder::When)));
        assert_eq!(action("    load(1).try"), Some(Action::Surround(Surrounder::TryCatchExpression)));
        assert_eq!(action("    val r = load(1).try"), None, "try only as a statement");
        let itor = template(find("itor").unwrap(), "list", None).unwrap();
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
        at_java(text, text.len(), &|_| ty.clone()).map(|(p, range, _, known)| {
            let (template, _) = template_java(p, &text[range.clone()], known.as_deref()).unwrap_or_else(|| (Template { name: Cow::Borrowed(""), description: Cow::Borrowed(""), value: Cow::Borrowed(""), vars: Cow::Owned(Vec::new()), contexts: Cow::Borrowed(&[]) }, Vec::new()));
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
        assert_eq!(java("        ok.else", Some("boolean")).unwrap().1, "if (!$SELECTION$) {\n$END$\n}");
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
        let (p, range, _, known) = at_java("        topics.for", 18, &|_| Some("List<? extends Topic>".to_owned())).unwrap();
        let (template, _) = template_java(p, &"        topics.for"[range], known.as_deref()).unwrap();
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
        let (p, range, _, known) = at_java("        x = new Foo().par", 25, &|_| None).unwrap();
        assert_eq!((p.key, &"        x = new Foo().par"[range]), ("par", "new Foo()"));
        let (template, imports) = template_java(java_find("opt"), "count", Some("int")).unwrap();
        assert_eq!((template.value.as_ref(), imports), ("OptionalInt.of($SELECTION$)$END$", vec!["java.util.OptionalInt".to_owned()]));
        let (template, imports) = template_java(java_find("opt"), "user", Some("User")).unwrap();
        assert_eq!((template.value.as_ref(), imports), ("Optional.ofNullable($SELECTION$)$END$", vec!["java.util.Optional".to_owned()]));
        assert_eq!(java("        x = items.stream", Some("int[]")).unwrap().0, "stream");
        assert_eq!(java("        x = items.stream", Some("List<String>")), None, "Arrays.stream takes an array");
        assert_eq!(java("        e.throw", Some("IOException")).unwrap().0, "throw");
        assert_eq!(java("        e.throw", Some("String")), None);
        assert_eq!(java_text("    x.sout\n}", 5, 10), "    x;\n}");
        assert_eq!(java_text("    f(x.par)", 7, 11), "    f(x)");
        let _ = known;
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
        let found = at_kotlin("    scores.for", 14, &|_| Some("Map<String, Int>".to_owned()), &|_| None).unwrap();
        assert_eq!(found.templates.iter().map(|p| p.example).collect::<Vec<_>>(), ["for ((key, value) in expr) {}", "for (item in expr) {}"]);
        assert_eq!(found.components.as_deref(), Some(&["key".to_owned(), "value".to_owned()][..]));
        let template = template(found.templates[0], "scores", found.components.as_deref()).unwrap();
        assert_eq!(template.value, "for (($COMPONENT0$, $COMPONENT1$) in $SELECTION$) {\n$END$\n}");
        assert_eq!(template.vars.iter().map(|v| v.default.as_ref()).collect::<Vec<_>>(), ["key", "value"]);
        let plain = at_kotlin("    names.for", 13, &|_| Some("List<String>".to_owned()), &|_| None).unwrap();
        assert_eq!(plain.templates.len(), 1);
        assert_eq!(plain.components, None);
    }

        #[test]
    fn keys_match_ignoring_case() {
        assert_eq!(find("nn").unwrap().example, "if (expr != null) {}");
        assert_eq!(find("listof").unwrap().key, "listOf");
        assert!(find("n").is_none());
        assert_eq!(template(KOTLIN.iter().find(|p| p.key == "for" && p.ty == Ty::NotInt).unwrap(), "topics", None).unwrap().vars[0].default, "topic");
        assert!(template(find("val").unwrap(), "x", None).is_none());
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
