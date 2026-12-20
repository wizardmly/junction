//! Kotlin postfix completion (IntelliJ's `KotlinPostfixTemplateProvider`):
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
/// `Int`. Not here: `for destructuring` (a map's `(key, value)`).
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

/// The postfix template typed before `cursor` (`expr.key`) that applies
/// there: with the expression's range and the dot.
#[cfg(test)]
pub fn at(text: &str, cursor: usize) -> Option<(&'static Postfix, std::ops::Range<usize>, usize)> {
    at_typed(text, cursor, &|_| false)
}

/// The postfix template typed before `cursor` (`expr.key`) that applies
/// there, with the expression's range and the dot; `is_int` telling whether the expression at a range is an
/// `Int` (beyond an integer literal).
pub fn at_typed(text: &str, cursor: usize, is_int: &dyn Fn(std::ops::Range<usize>) -> bool) -> Option<(&'static Postfix, std::ops::Range<usize>, usize)> {
    let b = text.as_bytes();
    let mut key = cursor;
    while key > 0 && is_ident(b[key - 1]) {
        key -= 1;
    }
    if key == cursor || key == 0 || b[key - 1] != b'.' {
        return None;
    }
    let typed = &text[key..cursor];
    let first = find(typed)?;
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
    let expr = &text[start..end];
    let int = std::cell::OnceCell::new();
    let int = || *int.get_or_init(|| is_int_literal(expr) || is_int(start..end));
    let p = KOTLIN.iter().filter(|p| p.key.eq_ignore_ascii_case(typed)).find(|p| match p.ty {
        Ty::Any => true,
        Ty::Boolean => maybe_boolean(expr),
        Ty::Int => int(),
        Ty::NotInt => !int(),
    })?;
    Some((p, start..end, dot))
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
pub fn template(p: &Postfix, expr: &str) -> Option<Template> {
    let Action::Template(value) = p.action else { return None };
    let value = if p.key == "not" && needs_parentheses(expr) { "!($SELECTION$)$END$" } else { value };
    let var = |name: &'static str, default: String| Var { name: Cow::Borrowed(name), default: Cow::Owned(default), stop: true, copy_of: None, computed: None, skip: false };
    let mut vars = Vec::new();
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
    Some(Template { name: Cow::Borrowed(p.key), description: Cow::Borrowed(p.example), value: Cow::Borrowed(value), vars: Cow::Owned(vars), contexts: Cow::Borrowed(&[]) })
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
        let template = template(int, "42").unwrap();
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
        let itor = template(find("itor").unwrap(), "list").unwrap();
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

    #[test]
    fn keys_match_ignoring_case() {
        assert_eq!(find("nn").unwrap().example, "if (expr != null) {}");
        assert_eq!(find("listof").unwrap().key, "listOf");
        assert!(find("n").is_none());
        assert_eq!(template(find("for").unwrap(), "topics").unwrap().vars[0].default, "topic");
        assert!(template(find("val").unwrap(), "x").is_none());
    }
}
