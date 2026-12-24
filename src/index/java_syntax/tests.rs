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
