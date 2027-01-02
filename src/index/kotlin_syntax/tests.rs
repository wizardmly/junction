//! What is expected here is what IntelliJ's parser says of the same code.

use super::*;

/// The errors' places in the text and their messages.
fn errors(text: &str) -> Vec<(usize, usize, &'static str)> {
    errors_of(syntax_errors(text, false))
}

fn errors_of(errors: Option<Vec<SyntaxError>>) -> Vec<(usize, usize, &'static str)> {
    errors.unwrap().into_iter().map(|e| (e.range.start, e.range.end, e.message)).collect()
}

/// The texts have a `^` where something is missing and what doesn't belong
/// there between `«` and `»`.
fn check(cases: &[(&str, &[&str])]) {
    for (text, messages) in cases {
        let (mut plain, mut places) = (String::new(), Vec::new());
        for c in text.chars() {
            match c {
                '^' => places.push((plain.len(), plain.len())),
                '«' => places.push((plain.len(), usize::MAX)),
                '»' => places.last_mut().unwrap().1 = plain.len(),
                c => plain.push(c),
            }
        }
        assert_eq!(places.len(), messages.len(), "{text}");
        let expected: Vec<_> = places.into_iter().zip(*messages).map(|((start, end), m)| (start, end, *m)).collect();
        assert_eq!(errors(&plain), expected, "{text}");
    }
}

#[test]
fn whole_code_has_no_errors() {
    let text = r##"#!/usr/bin/env kotlin
@file:JvmName("A") @file:[B C]
package a.b.`c d`

import a.b.*
import a.B.Entry as E;

/** A. */
@Anno(value = [1, 2], other = Inner("x")) // comment
public abstract class A<in T : B?, out U, reified V>
@Inject internal constructor(private val a: Int = 1, vararg b: String, c: (Int, x: Int) -> Unit = {},) :
    B<T, *>(a, *b), C by c(), @D suspend () -> Unit where T : X, U : Y {
    init { x = 1 }
    constructor() : this(1) { }
    constructor(a: Int) : super()
    val x get() = 1
    var y: Int = 1
        @Inject private set
    var z: Int
        get() { return field }
        set(value) { field = value }; val zz = 1
    val ((Int) -> Unit).n by lazy { 1 }
    val names: List<String>
        field = mutableListOf()
    protected inline fun <R : Any, reified S> List<R>?.f(noinline a: R.() -> S, b: Int = 2): S? where S : B = a()
    override operator fun plus(other: (Int) -> (String) -> Map<A, List<List<B>>>): T & Any { return null!! }
    companion object : B() { const val A = 1 }
    enum class Q(val a: Int) { X(1) { override fun m() {} }, Y(2), ; fun m() {} }
    data object O
    inner class I; annotation class N
    sealed interface S { fun m(); }
    @JvmInline value class V(val v: Int)
    fun interface F { fun a() }
    typealias L<T> = Map<T, *>
    context(a: A, B) fun g() {}
}

expect fun h(): dynamic
private tailrec suspend fun main(args: Array<String>) {
    val (a, _) = b; val [c, d] = e
    (val f, var g = h) = i
    @Suppress("X") var x: Int? = 1
    lateinit var y: String
    label@ for ((i, v) in xs.withIndex()) { if (i > 1) continue@label else break }
    for (i: Int in 0..<10 step 2) print(i)
    while (true); do x++ while (x < 10)
    do { val q = 1 } while (q > 1)
    val r = when (val s = x) {
        null, in 1..2, !in 3..4 -> 1
        is String, !is Int if s > 1 -> { 2 }
        else -> throw X()
    }
    when { a < b -> c; else -> d }
    val t = try { 1 } catch (e: Exception) { 2 } finally { }
    val u = object : A(), B { override fun m() {} }
    val w = fun Int.(a: Int): Int { return@w a }
    val l = { a: Int, (b, c): D -> a }
    xs.map { it + 1 }.filter(::p) { it }?.b!!.c[1, 2]::class
    a?.b ?: return
    f<A, B>(1, c = 2, *d) { x, y -> }
    if (a < b && c > d || !e and f) g else if (h) i else { }
    x += -1 + 0x1F + 1_000L + 1.5e-3f + 0b1u - 'a'.code - '\u0041'.code - '\n'.code
    val m = "a $x ${y.z { "in $it" }} \$ $ \n" + $$"""raw $x $$y "q" $${z}"""" as? List<*>
    List<Int>::size; A?::b; super<B>@A.m(); this@A.x === y; a !== b
    a
        .b()
        // comment
        ?.c()
        ?: d
    @A { b }
    fun local() = Unit
    class Local { }
    a to b to c; return
}
/* nested /* comment */ */
"##;
    assert_eq!(errors(text), []);
    assert_eq!(errors(""), []);
}

#[test]
fn unfinished_statements() {
    check(&[
        ("fun f() {\n    foo.^\n}\n", &["Expecting an element"]),
        ("fun f() {\n    foo?.^\n}\n", &["Expecting an element"]),
        ("fun f() {\n    foo.bar(\n^}\n", &["Expecting an argument"]),
        ("fun f() {\n    foo.bar(1^\n}\n", &["Expecting ')'"]),
        ("fun f() {\n    foo.bar(1,\n^}\n", &["Expecting an argument"]),
        ("fun f() {\n    foo.bar(a =^\n}\n", &["Expecting an argument"]),
        ("fun f() {\n    foo\n    .^\n}\n", &["Expecting an element"]),
        ("fun f() {\n    val^\n}\n", &["Expecting property name or receiver type"]),
        ("fun f() {\n    val x =^\n}\n", &["Expecting an expression"]),
        ("fun f() {\n    val x: \n^}\n", &["Type expected"]),
        ("fun f() {\n    val x: List<\n^}\n", &["Type expected"]),
        ("fun f() {\n    val x = a +^\n}\n", &["Expecting an element"]),
        ("fun f() {\n    val x = a ?:^\n}\n", &["Expecting an element"]),
        ("fun f() {\n    val x = a as\n^}\n", &["Type expected"]),
        ("fun f() {\n    val (a, b^\n}\n", &["Expecting ')'"]),
        ("fun f() {\n    val x by^\n}\n", &["Expecting an expression"]),
        ("fun f() {\n    x =^\n}\n", &["Expecting an element"]),
        ("fun f() {\n    if^\n^}\n", &["Expecting a condition in parentheses '(...)'", "Expecting an expression"]),
        ("fun f() {\n    if (\n^}\n", &["Expecting an expression"]),
        ("fun f() {\n    if (a^\n^}\n", &["Expecting ')", "Expecting an expression"]),
        ("fun f() {\n    if (a)\n^}\n", &["Expecting an expression"]),
        ("fun f() {\n    if (a) b else\n^}\n", &["Expecting an expression"]),
        ("fun f() {\n    while (a)\n^}\n", &["Expecting an expression"]),
        ("fun f() {\n    for (\n^}\n", &["Expecting a variable name"]),
        ("fun f() {\n    for (a^\n^}\n", &["Expecting 'in'", "Expecting an expression"]),
        ("fun f() {\n    for (a in\n^}\n", &["Expecting an expression"]),
        ("fun f() {\n    for (a in b)\n^}\n", &["Expecting an expression"]),
        ("fun f() {\n    do { }^\n}\n", &["Expecting 'while' followed by a post-condition"]),
        ("fun f() {\n    try { }^\n}\n", &["Expecting 'catch' or 'finally'"]),
        ("fun f() {\n    try { } catch^\n}\n", &["Expecting exception variable declaration"]),
        ("fun f() {\n    try { } catch (e: A)^\n}\n", &["Expecting a block: { ... }"]),
        ("fun f() {\n    when (a) {\n        1^ }\n}\n", &["Expecting '->'"]),
        ("fun f() {\n    when (a) {\n        is^ -> b\n    }\n}\n", &["Expecting a type"]),
        ("fun f() {\n    when (a) {\n        b^\n    }\n}\n", &["Expecting '->'"]),
        ("fun f() {\n    throw^\n}\n", &["Expecting an expression"]),
        ("fun f() {\n    return«@»\n}\n", &["Label must be named"]),
        ("fun f() {\n    a[^\n}\n", &["Expecting an index element"]),
        ("fun f() {\n    a.let { b ->\n}^\n", &["Expecting '}'"]),
        ("fun f() {\n    a.let { b, \n^}^\n", &["Expecting parameter name", "Expecting '}'"]),
        ("fun f() {\n    A::\n^}\n", &["Expecting an identifier"]),
        ("fun f() {\n    \"${a^\"^\n}^\n", &["Expecting '}'", "Expecting '\"'", "Expecting '\"'"]),
        ("fun f() {\n    \"abc^\n}\n", &["Expecting '\"'"]),
        ("fun f() {\n    fun f(^\n}\n", &["Expecting ')'"]),
        ("fun f() {\n    object :\n^}\n", &["Type expected"]),
    ]);
}

#[test]
fn unfinished_members() {
    check(&[
        ("class A {\n    val^\n\n    override fun next() { }\n}\n", &["Expecting property name or receiver type"]),
        ("class A {\n    val x:\n\n    override^ fun next() { }\n}\n", &["Property getter or setter expected"]),
        ("class A {\n    val x =\n\n    override^ fun next() { }\n}\n", &["Property getter or setter expected"]),
        ("class A {\n    val x: Int get() =\n\n    override^ fun next() { }\n}\n", &["Property getter or setter expected"]),
        ("class A {\n    private\n\n    override fun next() { }\n}\n", &[]),
        ("class A {\n    private lateinit var^\n\n    override fun next() { }\n}\n", &["Expecting property name or receiver type"]),
        ("class A {\n    fun\n\n    override^ fun next() { }\n}\n", &["Expecting '('"]),
        ("class A {\n    fun f^\n\n    override fun next() { }\n}\n", &["Expecting '('"]),
        ("class A {\n    fun f(\n\n    override «fun»^ next^«(»«)» ^{ }\n}\n", &["Parameter name expected", "Expecting comma or ')'", "Expecting comma or ')'", "Expecting ')'", "Expecting member declaration", "Expecting member declaration"]),
        ("class A {\n    fun f(a^\n\n    override «fun»^ next^«(»«)» ^{ }\n}\n", &["Expecting comma or ')'", "Parameter name expected", "Expecting comma or ')'", "Expecting comma or ')'", "Expecting ')'", "Expecting member declaration", "Expecting member declaration"]),
        ("class A {\n    fun f(a:\n\n    override^ «fun» «next»«(»«)» ^{ }\n}\n", &["Expecting comma or ')'", "Expecting ')'", "Expecting member declaration", "Expecting member declaration", "Expecting member declaration", "Expecting member declaration"]),
        ("class A {\n    fun f(a: Int^\n\n    override «fun»^ next^«(»«)» ^{ }\n}\n", &["Expecting comma or ')'", "Parameter name expected", "Expecting comma or ')'", "Expecting comma or ')'", "Expecting ')'", "Expecting member declaration", "Expecting member declaration"]),
        ("class A {\n    fun f(a: Int,\n\n    override «fun»^ next^«(»«)» ^{ }\n}\n", &["Parameter name expected", "Expecting comma or ')'", "Expecting comma or ')'", "Expecting ')'", "Expecting member declaration", "Expecting member declaration"]),
        ("class A {\n    fun f():\n\n    override fun next() { }\n}\n", &[]),
        ("class A {\n    fun f() =\n\n    override fun next() { }\n}\n", &[]),
        ("class A {\n    fun f() {\n\n    override fun next() { }\n}^\n", &["Missing '}"]),
        ("class A {\n    fun <T\n\n    «override»^ fun next() { }\n}\n", &["Missing '>'", "Expecting function name or receiver type"]),
        ("class A {\n    fun String.\n\n    override^ fun next() { }\n}\n", &["Expecting '('"]),
        ("class A {\n    class\n\n    override fun next() { }\n}\n", &[]),
        ("class A {\n    class B(\n\n    override «fun» «next»^«(»«)» ^{ }\n}\n", &["Parameter name expected", "Parameters must have type annotation", "Expecting comma or ')'", "Expecting ')'", "Expecting member declaration", "Expecting member declaration"]),
        ("class A {\n    class B(val\n\n    override «fun»^ next«(») { }\n}\n", &["Parameters must have type annotation", "Expecting comma or ')'", "Parameters must have type annotation"]),
        ("class A {\n    class B :\n\n    override fun next() { }\n}\n", &[]),
        ("class A {\n    class B : C(\n\n    override^ fun next() { }^\n}\n", &["Expecting ','", "Expecting ')'"]),
        ("class A {\n    class B {\n\n    override fun next() { }\n}^\n", &["Missing '}"]),
        ("class A {\n    object\n\n    override fun next() { }\n}\n", &[]),
        ("class A {\n    companion object :\n\n    override fun next() { }\n}\n", &[]),
        ("class A {\n    enum class E { A, B^\n\n    override fun next() { }\n}^\n", &["Expecting ';' after the last enum entry or '}' to close enum class body", "Missing '}"]),
        ("class A {\n    constructor^\n\n    override fun next() { }\n}\n", &["Expecting '('"]),
        ("class A {\n    constructor() :^\n\n    override fun next() { }\n}\n", &["Expecting a 'this' or 'super' constructor call"]),
        ("class A {\n    init^\n\n    override fun next() { }\n}\n", &["Expecting '{' after 'init'"]),
        ("class A {\n    «@»\n\n    override fun next() { }\n}\n", &["Expected annotation identifier after '@'"]),
        ("class A {\n    @Foo(\n\n    override^ fun next() { }^\n}\n", &["Expecting ','", "Expecting ')'"]),
        ("class A {\n    typealias A\n\n    «override» ^fun next() { }\n}\n", &["Expecting '='", "Type expected"]),
        ("class A {\n    typealias A =\n\n    override fun next() { }\n}\n", &[]),
        ("class A {\n    override fun f(a: List<Int^) { }\n\n    override fun next() { }\n}\n", &["Expecting a '>'"]),
        ("class A {\n    «foo»\n\n    override fun next() { }\n}\n", &["Expecting member declaration"]),
    ]);
}

#[test]
fn what_does_not_belong() {
    check(&[
        ("import^", &["Expecting qualified name"]),
        ("import a.^", &["Import must be placed on a single line"]),
        ("package a.^\n", &["Package name must be a '.'-separated identifier list placed on a single line"]),
        ("class A { }«}»", &["Expecting a top level declaration"]),
        ("fun f() { a() b(^) }", &["Expecting an expression"]),
        ("fun f() { «)» }", &["Expecting an element"]),
        ("class A { «]» }", &["Expecting member declaration"]),
        ("fun f(a^ b: Int) { }", &["Expecting comma or ')'"]),
        ("val «(a, b)» = c", &["Destructuring declarations are only allowed for local variables/values"]),
        ("fun f() { val x = 1 «2 3» }", &["Unexpected tokens (use ';' to separate expressions on the same line)"]),
        ("fun f() { a(1^ 2) }", &["Expecting ','"]),
        ("/* a^", &["Unclosed comment"]),
        ("fun f() { x = 'ab }^", &["Expecting '}'"]),
        ("fun a.b.() { }", &[]),
        ("«foo»«(»«)»", &["Expecting a top level declaration", "Expecting a top level declaration", "Expecting a top level declaration"]),
        ("class A(b^) { }", &["Parameters must have type annotation"]),
        ("fun f() { \"$x ${y} $«if»\" }", &["Keyword cannot be used as a reference"]),
        ("fun f(vararg) { }", &[]),
        ("fun f() { g(b c^) }", &["Expecting an element"]),
        ("«when» «(»«a»«)» ^{ }", &["Expecting a top level declaration", "Expecting a top level declaration", "Expecting a top level declaration", "Expecting a top level declaration", "Expecting a top level declaration"]),
        ("fun f() { a.b<C>::d«(1)» }", &["This syntax is reserved for future use; to call a reference, enclose it in parentheses: (foo::bar)(args)"]),
        ("fun f() { return^ @a b }", &["There should be no space or comments before '@' in label reference"]),
        ("enum class A { B^ «C» }", &["Expecting ';' after the last enum entry or '}' to close enum class body", "Expecting member declaration"]),
        ("class A { fun () { } }", &[]),
        ("fun <A> f«<B>»() { }", &["Only one type parameter list is allowed for a function"]),
        ("fun f() { when (a) { b && c -> d } }", &[]),
        ("var x: Int «foo»", &["Property getter or setter expected"]),
        ("@file:A «B»", &["Expecting a top level declaration"]),
        ("class A : B by^", &["Expecting an expression"]),
    ]);
}

#[test]
fn an_error_in_a_block_stays_in_it() {
    let text = "class A {\n    fun f() {\n        a.b(\n    }\n\n    fun g() {\n        c.map { val x = }\n    }\n}\n";
    let lines: Vec<usize> = errors(text).iter().map(|e| text[..e.0].matches('\n').count() + 1).collect();
    assert_eq!(lines, [4, 7]);
}

#[test]
fn a_script_has_statements() {
    let script = |text| errors_of(syntax_errors(text, true));
    let text = "import a.b\n\nplugins {\n    id(\"c\") version \"1\"\n}\n\nval x by extra(1)\nfoo.bar = x\n";
    assert_eq!(script(text), []);
    assert_eq!(script("a.\nval x = 1\n"), [(2, 2, "Expecting an element")]);
    assert_eq!(script("a }"), [(2, 3, "Unexpected symbol")]);
}

#[test]
fn deep_or_endless_code_is_given_up() {
    for text in [
        "(", "{", "a[", "a(", "a.b { ", "if (a) ", "if (a) b else ", "when (a) { b -> ", "try { ", "-", "@A ", "l@ ", "\"${", "a<", "a as (", "object { val x = ",
        "fun f(a: B = ", "a = ", "return ", "throw ", "x ?: ", "fun f() { ", "class A { ", "val x: A<", "val x: (", "val x: suspend ", "for (a in ",
    ] {
        let text = text.repeat(20_000);
        for text in [format!("fun f() {{ {text} }}"), format!("class A {{ val x = {text} }}"), text] {
            syntax_errors(&text, false);
            syntax_errors(&text, true);
        }
    }
}

/// The parts of `text` with each style, but for keywords.
fn colored<'a>(text: &'a str, script: bool) -> Vec<(&'static str, Vec<&'a str>)> {
    let mut out: Vec<(&str, Vec<&str>)> = Vec::new();
    for (part, style) in if script { script_colors(text) } else { file_colors(text) } {
        match out.iter_mut().find(|(s, _)| *s == style) {
            _ if style == "keyword" => {}
            Some((_, parts)) => parts.push(&text[part]),
            None => out.push((style, vec![&text[part]])),
        }
    }
    out.sort();
    out
}

fn keywords(text: &str) -> Vec<&str> {
    file_colors(text).into_iter().filter(|(_, style)| *style == "keyword").map(|(part, _)| &text[part]).collect()
}

#[test]
fn keywords_are_only_where_they_mean_something() {
    let text = "package a.data\n\ninternal data class A(val data: Int, var open: Int) {\n    constructor() : this(1, 2)\n    \
                val by by lazy { it as? B }\n    init { return get(data !in open, inner is C) }\n    val x get() = field\n}\n";
    let expected = "package internal data class val var constructor this val by as? init return !in is val get";
    assert_eq!(keywords(text).join(" "), expected);
    // What isn't finished takes nothing from what follows.
    let text = "class A {\n    fun f() {\n        val x = when (a) {\n            b ->\n    }\n\n    private suspend fun data() = 1\n}\n";
    assert_eq!(keywords(text), ["class", "fun", "val", "when", "private", "suspend", "fun"]);
}

#[test]
fn names_have_the_colors_of_what_they_declare() {
    let text = "const val A = 1\nval String.b get() = 2\nannotation class C\nenum class D { E, F }\n\
                class G<T>(val h: Int, var i: Int, j: Int) {\n    var k = 1\n    fun <R> l(m: T) {\n        var n = 1\n        \
                val o = 2\n        val (p) = m\n        var (q) = m\n    }\n}\n";
    let numbers = vec!["1", "2", "1", "1", "2"];
    let expected = vec![
        ("attribute", vec!["C"]),
        ("constant", vec!["A", "b", "E", "F"]),
        ("function", vec!["l"]),
        ("number", numbers),
        ("property", vec!["h", "i", "k"]),
        ("type.parameter", vec!["T", "R", "T"]),
        ("variable.mutable", vec!["i", "k", "n", "q"]),
    ];
    assert_eq!(colored(text, false), expected);
    assert_eq!(colored("val a = b\nif (a) { val c = a }", true), [("property", vec!["a"])]);
}

#[test]
fn calls_arguments_labels_and_lambdas_are_colored() {
    let text = "@file:A(b = 1)\n@C(d = 2) fun e() = f(g = h.i, *j) { k -> l@ while (k) { it; break@l } }.m { it }\n\
                var n = 3\n    set(o) { field = o }\nval p = field\n";
    let expected = vec![
        ("argument", vec!["g ="]),
        ("attribute", vec!["@file:A", "@C"]),
        ("constant", vec!["n", "p"]),
        ("emphasis.strong", vec!["{", "->", "}", "{", "it", "}", "field"]),
        ("function", vec!["e"]),
        ("label.name", vec!["l@", "@l"]),
        ("number", vec!["1", "2", "3"]),
        ("property.access", vec!["i"]),
        ("variable.mutable", vec!["n", "field"]),
    ];
    assert_eq!(colored(text, false), expected);
}

#[test]
fn strings_and_comments_are_colored() {
    let text = "/** A [b.C], [d][E].\n * @param f g\n * @see h.I\n */\nval j = \"k\\n$l ${m}\" + 'n' // o\n/* p */\n";
    let expected = vec![
        ("comment", vec!["// o", "/* p */"]),
        ("comment.doc", vec!["/** A [b.C], [d][E].\n * @param f g\n * @see h.I\n */"]),
        ("comment.doc.link", vec!["[b.C]", "[E]", "f", "h.I"]),
        ("comment.doc.tag", vec!["@param", "@see"]),
        ("constant", vec!["j"]),
        ("string", vec!["\"", "k", " ", "\"", "'n'"]),
        ("string.escape", vec!["\\n", "$", "${", "}"]),
    ];
    assert_eq!(colored(text, false), expected);
}

#[test]
fn a_preview_without_a_name_is_a_script_when_only_that_fits() {
    let script = "plugins {\n    id(\"a\")\n}\nval b = 1\n";
    assert_eq!(colors(script), script_colors(script));
    let file = "package a\n\nval b = 1\n}\nfoo(\n";
    assert_eq!(colors(file), file_colors(file));
}

#[test]
fn doc_links_are_checked() {
    check(&[("/** [a.^] [b.c] [d][e] [f](g) */", &["Identifier expected"])]);
}

#[test]
fn names_that_take_the_project_to_tell() {
    use super::{Reference, Used, references};
    let told = |text: &str, script: bool| -> Vec<(String, Used, bool)> {
        references(text, script).into_iter().map(|Reference { range, used, called }| (text[range].to_owned(), used, called)).collect()
    };
    let of = |names: &[(&str, Used, bool)]| names.iter().map(|(n, u, c)| ((*n).to_owned(), *u, *c)).collect::<Vec<_>>();
    use Used::*;
    // Parameters, variables and type parameters are known where they are
    // declared and not outside of it.
    let text = "fun <T> f(a: T, b: B) { val c = a; run { d -> c + d }; g(c, e) }\nval h = c\n";
    let expected = [("B", Type, false), ("run", Name, true), ("g", Name, true), ("e", Name, false), ("c", Name, false)];
    assert_eq!(told(text, false), of(&expected));
    // A class's plain parameters aren't known in its functions.
    let text = "class A(b: Int, val c: Int) { val d = b; fun e() = b + c }\n";
    assert_eq!(told(text, false), of(&[("Int", Type, false), ("Int", Type, false), ("b", Name, false), ("c", Name, false)]));
    let text = "import a.b\nval x = c.d(1 e 2, ::f, \"$g ${h}\") as I.J\n";
    let expected = [
        ("a", Import, false), ("b", Import, false), ("c", Name, false), ("d", Member, true), ("e", Infix, false), ("f", Reference, false), ("g", Name, false),
        ("h", Name, false), ("I", Type, false), ("J", TypeMember, false),
    ];
    assert_eq!(told(text, false), of(&expected));
}

#[test]
fn a_typed_name_is_a_types_where_a_type_can_start() {
    let at = |text: &str| {
        let end = text.find('^').unwrap();
        let plain = text.replace('^', "");
        let start = plain[..end].trim_end_matches(|c: char| c.is_alphanumeric()).len();
        in_type(&plain, false, start, end)
    };
    for text in [
        "val a: Str^",
        "val a: List<out Str^> = x",
        "val a = x as Str^",
        "val a = x is\n    Str^",
        "fun Str^.f() {}",
        "val Str^.size get() = 1",
        "val a: @Composable Col^",
        "val a: // the name\n    Str^",
        "typealias A = Str^",
        "class A<T> where T : Str^",
        "class A : Str^",
        "val f: (Str^",
        "val f: (Int, Str^",
        "val f: Map<String, Str^",
        "fun f(g: (a: Int) -> Str^",
        "class A : B(1), Str^",
        "@[Str^",
        "val a: /* the name */ Str^",
        "val a: Foo = b as Str^",
        "fun Str^?.f() {}",
    ] {
        assert!(at(text), "{text}");
    }
    for text in ["fun f() {\n    Str^\n}", "fun f() {\n    g()\n    val a = b\n    Str^\n}", "fun f() { a = 1; Str^ }", "val a = Str^", "val tot^", "fun f() {\n    g()\n    Str^\n}", "val a = g()\nStr^", "val a = listOf(Str^", "val a = listOf(1, 2, Str^", "fun f(a: Int, Str^", "val a = b * Str^", "val a = b && Str^", "val a = \"x\" + Str^"] {
        assert!(!at(text), "{text}");
    }
}
