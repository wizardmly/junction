//! What is expected here is what IntelliJ's parser says of the same code.

use super::*;

/// The errors' places in the text and their messages.
fn errors(text: &str) -> Vec<(usize, usize, &'static str)> {
    syntax_errors(text).unwrap().into_iter().map(|e| (e.range.start, e.range.end, e.message)).collect()
}

/// `text` has a `^` where each of the messages is, with nothing covered.
fn check(text: &str, messages: &[&str]) {
    let mut places = Vec::new();
    let mut plain = String::new();
    for part in text.split_inclusive('^') {
        plain += part.trim_end_matches('^');
        if part.ends_with('^') {
            places.push(plain.len());
        }
    }
    let expected: Vec<_> = places.into_iter().zip(messages).map(|(at, m)| (at, at, *m)).collect();
    assert_eq!(expected.len(), messages.len(), "{text}");
    assert_eq!(errors(&plain), expected, "{text}");
}

fn check_statement(statement: &str, messages: &[&str]) {
    check(&format!("class A {{\n    void f() {{\n        {statement}\n    }}\n\n    int next;\n}}\n"), messages);
}

#[test]
fn whole_code_has_no_errors() {
    let text = r#"
@Deprecated package a.b;

import java.util.*;
import static java.util.Map.Entry;

/** A. */
@Anno(value = {1, 2}, other = @Inner("x")) // comment
public abstract sealed class A<T extends B & C, U> extends D<T[]> implements E, F.G<? super T> permits H {
    private final int[] a = {1, 2,}, b[] = new int[3][];
    static { x = 1; }
    A(String @NonNull ... args) throws X, Y { super(args); }
    <R> R g(@Nullable final T t, A<T, U> this) { return t == null ? (R) null : A.<R>of(t).<U>h()[0]; }
    abstract int h() throws IOException;
    int k() {
        for (int i = 0, n = 1; i < n; i++, n--) if (i > 1) continue; else break;
        for (var x : xs) { }
        for (;;) { }
        do x >>= 1; while (x >>> 2 >= 3 && !(y instanceof String s) || y instanceof Point(int x, var y));
        label: while (true) switch (x) { case 1, 2: default: break; }
        int z = switch (x) { case A, B -> 1; case String s when s.isEmpty() -> { yield 2; } default -> throw new X(); };
        try (var in = open(); this.out) { } catch (final A | B e) { } finally { }
        Runnable r = () -> { }, s = A::new, t = (a, b) -> a, u = (int a, String... b) -> { };
        Object o = new Object() { int q = 1; void m() { } };
        Class<?> c = int[].class, d = A.B.class, e = A[].class;
        synchronized (this) { assert x : "y"; }
        List<Map<String, List<String>>> l = new ArrayList<>();
        A.this.x = -1 + ~2; char q = '\''; String text = """
            "quoted" \""" // not a comment
            """;
        record P(int x, int... y) { P { } }
        enum Q { X, Y(1) { void m() { } }; Q(int a) { } }
        @interface I { int a() default 1; }
        l.stream().map(String::valueOf).forEach(System.out::println);
        a[i]++; 0x1F.8p1; 1e-3f; .5; 1_000L;
        final class Local { }
        return 1;
    }
    non-sealed interface N { }
};
interface B { default void m() { } private static void n() { } }
"#;
    assert_eq!(errors(text), []);
    assert_eq!(errors("void main() { IO.println(1); }\nint x;\n"), []);
    assert_eq!(errors(""), []);
}

#[test]
fn an_unfinished_statement_is_marked_at_its_end() {
    for (statement, messages) in [
        ("foo()^", &["';' expected"][..]),
        ("foo^", &["';' expected"]),
        ("foo.^^", &["Identifier expected", "';' expected"]),
        ("foo.\n        bar^", &["';' expected"]),
        ("foo.bar(^\n    ^}\n    void g() {", &["')' expected", "';' expected"]),
        ("foo.bar(1^\n    ^}\n    void g() {", &["',' or ')' expected", "';' expected"]),
        ("foo.bar(1,^^\n    ^}\n    void g() {", &["Expression expected", "',' or ')' expected", "';' expected"]),
        ("String s =^", &["Expression expected"]),
        ("String s = a^", &["';' expected"]),
        ("String s = a +^^", &["Expression expected", "';' expected"]),
        ("A a = new^^", &["Identifier expected", "';' expected"]),
        ("A a = new A^^", &["'(' or '[' expected", "';' expected"]),
        ("if^", &["'(' expected"]),
        ("if (^", &["Expression expected"]),
        ("if (a^", &["')' expected"]),
        ("if (a)^", &["Statement expected"]),
        ("while (a)^", &["Statement expected"]),
        ("for (int i = 0^", &["';' expected"]),
        ("for (A a :^^", &["Expression expected", "')' expected"]),
        ("do { }^", &["'while' expected"]),
        ("try { }^", &["'catch' or 'finally' expected"]),
        ("try { } catch^", &["'(' expected"]),
        ("switch (a)^", &["'{' expected"]),
        ("switch (a) { case 1^ }", &["':' or '->' expected"]),
        ("return^", &["';' expected"]),
        ("throw^", &["Expression expected"]),
        ("a[^^", &["Expression expected", "';' expected"]),
        ("a ? b^^", &["':' expected", "';' expected"]),
        ("foo()^\n        bar();\n        baz()^", &["';' expected", "';' expected"]),
    ] {
        check_statement(statement, messages);
    }
}

#[test]
fn an_unfinished_member_is_marked_at_its_end() {
    for (member, messages) in [
        ("private String^", &["Identifier expected"][..]),
        ("private String x^", &["';' expected"]),
        ("private String x =^", &["Expression expected"]),
        ("private String x = y^", &["';' expected"]),
        ("void f^", &["';' expected"]),
        ("void f()^", &["'{' or ';' expected"]),
        ("void f(String a)^", &["'{' or ';' expected"]),
        ("class B^", &["'{' expected"]),
        ("@Foo(^", &["Annotation attribute or ')' expected"]),
    ] {
        check(&format!("class A {{\n    int first;\n\n    {member}\n\n    /** Next. */\n    public String next() {{\n        return \"\";\n    }}\n}}\n"), messages);
    }
    // The next line isn't the variable's.
    check("class A {\n    int x^\n    foo() { }\n}\n", &["';' expected"]);
}

#[test]
fn what_does_not_belong_is_covered() {
    // Between `«` and `»`.
    for (text, message) in [
        ("class A { void f() { «)» } }", "Unexpected token"),
        ("class A { void f() { «else» } }", "'else' without 'if'"),
        ("class A { void f() { } } «}»", "'class' or 'interface' expected"),
        ("class A { «)» }", "Unexpected token"),
        ("class A { void f(int a «int b») { } }", "',' expected"),
        ("class A { } «/* x»", "Unclosed comment"),
        ("class A { char c = «'x;»\n; }", "Unclosed character literal"),
        ("class A { String s = «\"x;»\n; }", "Line end not allowed in string literals"),
    ] {
        let (start, end) = (text.find('«').unwrap(), text.find('»').unwrap() - '«'.len_utf8());
        assert_eq!(errors(&text.replace(['«', '»'], "")), [(start, end, message)], "{text}");
    }
}

#[test]
fn an_error_in_a_block_stays_in_it() {
    let text = "class A {\n    void f() {\n        foo.bar(\n    }\n\n    void g() {\n        int x\n    }\n}\n";
    let lines: Vec<usize> = errors(text).iter().map(|e| text[..e.0].matches('\n').count() + 1).collect();
    assert_eq!(lines, [3, 4, 7]);
    // Without its `}` the file lacks one.
    let text = "class A {\n    void f() {\n        x();\n";
    assert_eq!(errors(text), [(text.len() - 1, text.len() - 1, "'}' expected"), (text.len(), text.len(), "'}' expected")]);
}

#[test]
fn deep_or_endless_code_is_given_up() {
    for text in ["(".repeat(100_000), "x = a -> ".repeat(50_000), "{".repeat(100_000), "new A() {".repeat(50_000), "if (a) ".repeat(50_000), "a[".repeat(50_000), "A<".repeat(50_000), "(a) ".repeat(50_000)] {
        syntax_errors(&format!("class A {{ void f() {{ {text} }} }}"));
        syntax_errors(&format!("class A {{ int x = {text}; }}"));
    }
    assert_eq!(syntax_errors("module a.b {\n    requires c;\n}\n"), None);
}

/// The parts of `text` with each style, but for keywords.
fn colored(text: &str) -> Vec<(&'static str, Vec<&str>)> {
    let mut out: Vec<(&str, Vec<&str>)> = Vec::new();
    let mut found = colors(text);
    found.sort_by_key(|(part, _)| part.start);
    for (part, style) in found {
        match out.iter_mut().find(|(s, _)| *s == style) {
            _ if style == "keyword" => {}
            Some((_, parts)) => parts.push(&text[part]),
            None => out.push((style, vec![&text[part]])),
        }
    }
    out.sort();
    out
}

fn keywords(text: &str) -> String {
    let mut found = colors(text);
    found.sort_by_key(|(part, _)| part.start);
    found.into_iter().filter(|(_, style)| *style == "keyword").map(|(part, _)| &text[part]).collect::<Vec<_>>().join(" ")
}

#[test]
fn keywords_are_only_where_they_mean_something() {
    let text = "sealed interface A permits B { }\nnon-sealed class B implements A {\n    record R(int record) { }\n    boolean var = true;\n    \
                int f(Object o) {\n        var x = super.a == null;\n        return switch (o) { case B b when b.var -> { yield 1; } default -> 2; };\n    }\n}\n";
    let expected = "sealed interface permits non-sealed class implements record int boolean true int var super null return switch case when yield default";
    assert_eq!(keywords(text), expected);
    assert_eq!(keywords("class A {\n    record\n}\n"), "class record");
}

#[test]
fn members_are_told_from_variables() {
    let text = "class A {\n    static int s;\n    int f;\n    void m(int p) {\n        int l = p + f + s;\n        \
                if (l > 0) { int f = 1; g(f, this.f); }\n        g(f); m(l); this.m(l); A.g(a.b, a.c());\n    }\n    static void g(int... x) { }\n}\n";
    let expected = [
        ("constant", vec!["s", "s"]),
        ("function", vec!["m", "g"]),
        ("function.static", vec!["g", "g", "g"]),
        ("number", vec!["0", "1"]),
        ("property", vec!["f", "f", "f", "f", "b"]),
    ];
    assert_eq!(colored(text), expected);
    // From another class of the file, but for what is private there.
    let text = "class A { int a; private int b; static void f() { } }\nclass B extends A { int c = a + b; { f(); new A() { int d = a; }; } }\n";
    assert_eq!(colored(text), [("function", vec!["f"]), ("function.static", vec!["f"]), ("property", vec!["a", "b", "c", "a", "d", "a"])]);
    // A record's parts are its fields.
    assert_eq!(colored("record P(int x) { P { } int y() { return x; } }"), [("function", vec!["P", "y"]), ("property", vec!["x", "x"])]);
}

#[test]
fn names_from_other_files_are_told_by_how_they_look() {
    let text = "import static a.B.MAX;\nimport static a.B.call;\nimport a.URI;\nclass C {\n    Object o = java.util.List.of(MAX, call(), \
                Color.Red, R.id.text, a.length, TAG, URI.create(1).x);\n    Object p = Outer.Inner.create(Objects.<T>get(), C::f, C::g);\n    \
                static void f() { }\n    void g() { switch (o) { case Loading: } }\n}\n";
    let expected = [
        ("constant", vec!["MAX", "MAX", "Red", "text", "TAG", "Loading"]),
        ("function", vec!["f", "g"]),
        ("function.static", vec!["call", "of", "call", "create", "create", "get", "f"]),
        ("number", vec!["1"]),
        ("property", vec!["o", "length", "x", "p", "o"]),
    ];
    assert_eq!(colored(text), expected);
}

#[test]
fn variables_that_change_or_leave_their_method_are_marked() {
    let method = |body: &str| format!("class A {{ void m(int p) {{ {body} }} }}");
    let of = |body: &str, style: &str| -> Vec<String> {
        let text = method(body);
        let found = colored(&text).into_iter().find(|(s, _)| *s == style);
        found.map(|(_, parts)| parts.into_iter().map(str::to_owned).collect()).unwrap_or_default()
    };
    assert_eq!(of("p = 1; int a = 1, b, c = 2; a++; b = 2; f(a, b, c, p);", "variable.reassigned"), ["p", "p", "a", "a", "a", "p"]);
    assert_eq!(of("int a = ; a = 2;", "variable.reassigned"), [""; 0]);
    let text = "int a = 1; r = () -> f(a, p); new B(a) { int c = a; void n(int d) { f(d, c); } }; x = e -> e;";
    assert_eq!(of(text, "variable.captured"), ["a", "p", "a"]);
}

#[test]
fn unfinished_code_keeps_the_colors_after_it() {
    let text = "class A {\n    private String x\n\n    @Override\n    <T> T f(T t) { return foo. }\n    @a.\n}\n";
    let expected = [("attribute", vec!["@Override", "@a"]), ("function", vec!["f"]), ("type.parameter", vec!["T", "T", "T"])];
    assert_eq!(colored(text), expected);
}

#[test]
fn literals_and_comments_have_their_parts() {
    let text = "/**\n * A {@link B#c(int)} <b>x</b> &lt;\n * @param <T> a\n * {@code\n * @see\n */\nclass A { // a\n    /* b */ String s = \"a\\n\"; char c = '\\u0041';\n}\n";
    let expected = [
        ("comment", vec!["// a", "/* b */"]),
        ("comment.doc", vec![&text[..text.find("\nclass").unwrap()]]),
        ("comment.doc.link", vec!["<T>"]),
        ("comment.doc.markup", vec!["<b>", "</b>", "&lt;"]),
        ("comment.doc.reference", vec!["B", "c", "int"]),
        ("comment.doc.tag", vec!["@link", "@param", "@code", "@see"]),
        ("property", vec!["s", "c"]),
        ("string", vec!["\"a\\n\"", "'\\u0041'"]),
        ("string.escape", vec!["\\n", "\\u0041"]),
    ];
    assert_eq!(colored(text), expected);
}
