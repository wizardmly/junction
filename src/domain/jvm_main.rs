//! The `main` functions of a Java or Kotlin file, which the editor can run:
//! IntelliJ's `PsiMethodUtil.isMainMethod` and `KotlinMainFunctionDetector`,
//! over the tokens.

use super::testing::{Tok, tokens};

/// A place with a run icon: a `main` function, or the Java class that
/// declares one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MainMark {
    /// 0-based line of the function's or class's name.
    pub line: u32,
    /// The 0-based line its body ends on.
    pub end: u32,
    /// The JVM class `java` starts: `com.example.Main`,
    /// `com.example.UtilsKt`.
    pub class: String,
    /// The class's own icon, not the function's.
    pub of_class: bool,
}

impl MainMark {
    /// The run configuration's name, as IntelliJ gives it: `Main`,
    /// `UtilsKt`.
    pub fn name(&self) -> String {
        simple_name(&self.class)
    }

    /// What Run and Debug are on: `Main.main()`.
    pub fn label(&self) -> String {
        format!("{}.main()", self.name())
    }
}

pub fn simple_name(class: &str) -> String {
    class.rsplit('.').next().unwrap_or(class).replace('$', ".")
}

/// The `main` at a line: the innermost one holding it, else the file's first.
pub fn main_at(marks: &[MainMark], line: u32) -> Option<&MainMark> {
    marks
        .iter()
        .filter(|m| m.line <= line && line <= m.end)
        .max_by_key(|m| m.line)
        .or_else(|| marks.first())
}

struct Scope {
    name: String,
    line: u32,
    /// The brace depth inside its body.
    depth: usize,
    interface: bool,
    object: bool,
    companion: bool,
    has_main: bool,
}

/// The mains of `file` (its name decides Kotlin, and a top-level
/// function's class), in line order.
pub fn find_mains(file: &str, text: &str) -> Vec<MainMark> {
    let kotlin = file.ends_with(".kt");
    if !(kotlin || file.ends_with(".java")) || !text.contains("main") {
        return Vec::new();
    }
    let toks = tokens(text);
    let ident = |i: usize| match toks.get(i) {
        Some((Tok::Ident(s), _)) => Some(s.as_str()),
        _ => None,
    };
    let sym = |i: usize| match toks.get(i) {
        Some((Tok::Sym(c), _)) => Some(*c),
        _ => None,
    };
    // The token after the bracket that closes the one at `i`.
    let after = |i: usize| {
        let mut depth = 0usize;
        let mut j = i;
        while j < toks.len() {
            match sym(j) {
                Some('(') | Some('<') => depth += 1,
                Some(')') | Some('>') => {
                    depth = depth.saturating_sub(1);
                    if depth == 0 {
                        return j + 1;
                    }
                }
                _ => {}
            }
            j += 1;
        }
        j
    };
    let mut package = String::new();
    let mut jvm_name = None;
    let mut scopes: Vec<Scope> = Vec::new();
    let mut marks: Vec<MainMark> = Vec::new();
    // Mains in Kotlin's top level, their class known at the end.
    let mut top_level: Vec<usize> = Vec::new();
    // `main(args)` wins over `main()` in the same file.
    let mut without_arguments: Vec<usize> = Vec::new();
    let mut with_arguments = false;
    let (mut depth, mut parens) = (0usize, 0usize);
    // Since the last declaration: modifiers and annotations.
    let (mut is_public, mut is_static, mut jvm_static) = (false, false, false);
    let mut pending: Option<Scope> = None;
    // The main just declared: its mark, and its body's depth once open.
    let mut body: Option<(usize, Option<usize>)> = None;
    let fqn = |scopes: &[Scope], package: &str| {
        let names: Vec<&str> = scopes.iter().map(|c| c.name.as_str()).collect();
        if package.is_empty() { names.join("$") } else { format!("{package}.{}", names.join("$")) }
    };
    let mut i = 0;
    while i < toks.len() {
        let line = toks[i].1;
        match &toks[i].0 {
            Tok::Sym('@') => {
                let mut j = i + 1;
                let mut names = Vec::new();
                while let Some(name) = ident(j) {
                    names.push(name);
                    if matches!(sym(j + 1), Some('.') | Some(':')) && ident(j + 2).is_some() {
                        j += 2;
                    } else {
                        break;
                    }
                }
                jvm_static |= names.last() == Some(&"JvmStatic");
                let file_name = names == ["file", "JvmName"];
                j += 1;
                if sym(j) == Some('(') {
                    if file_name {
                        // The string is not a token: read it off its line.
                        jvm_name = text.lines().nth(toks[j].1 as usize).and_then(|l| l.split('"').nth(1)).map(str::to_owned);
                    }
                    j = after(j);
                }
                i = j;
                continue;
            }
            Tok::Sym('(') => parens += 1,
            Tok::Sym(')') => parens = parens.saturating_sub(1),
            Tok::Sym('{') if parens == 0 => {
                depth += 1;
                if let Some((ix, None)) = body {
                    body = Some((ix, Some(depth)));
                }
                if let Some(mut scope) = pending.take() {
                    scope.depth = depth;
                    scopes.push(scope);
                }
                (is_public, is_static, jvm_static) = (false, false, false);
            }
            Tok::Sym('}') if parens == 0 => {
                if let Some((ix, open)) = body {
                    if open.is_none_or(|d| d == depth) {
                        marks[ix].end = line;
                        body = None;
                    }
                }
                if scopes.last().is_some_and(|c| c.depth == depth) {
                    let class = fqn(&scopes, &package);
                    let scope = scopes.pop().unwrap();
                    if scope.has_main && !kotlin {
                        marks.push(MainMark { line: scope.line, end: line, class, of_class: true });
                    }
                }
                depth = depth.saturating_sub(1);
                pending = None;
                (is_public, is_static, jvm_static) = (false, false, false);
            }
            Tok::Sym(';') if parens == 0 => {
                pending = None;
                (is_public, is_static, jvm_static) = (false, false, false);
            }
            Tok::Ident(word) if parens == 0 => match word.as_str() {
                "package" if depth == 0 => {
                    let mut j = i + 1;
                    let mut parts = Vec::new();
                    while let Some(part) = ident(j) {
                        parts.push(part.to_owned());
                        if sym(j + 1) == Some('.') {
                            j += 2;
                        } else {
                            break;
                        }
                    }
                    package = parts.join(".");
                    i = j + 1;
                    continue;
                }
                "public" => is_public = true,
                "static" => is_static = true,
                "class" | "interface" | "object" | "enum" | "record" => {
                    // `Foo::class`, `Foo.class` are expressions.
                    let expression = matches!(i.checked_sub(1).and_then(sym), Some('.') | Some(':'));
                    // `record` is only a keyword before a name and its parts.
                    let keyword = word != "record" || sym(i + 2) == Some('(') || sym(i + 2) == Some('<');
                    if !expression && keyword {
                        let companion = word == "object" && i.checked_sub(1).and_then(ident) == Some("companion");
                        let name = ident(i + 1).filter(|n| *n != "class");
                        if name.is_some() || companion {
                            let name_at = if name.is_some() { i + 1 } else { i };
                            pending = Some(Scope {
                                name: name.unwrap_or("Companion").to_owned(),
                                line: toks[name_at].1,
                                depth: 0,
                                interface: word == "interface",
                                object: word == "object",
                                companion,
                                has_main: false,
                            });
                            i = name_at + 1;
                            continue;
                        }
                    }
                }
                "void" if !kotlin && ident(i + 1) == Some("main") && sym(i + 2) == Some('(') => {
                    // `static void main(String[] args)`; public unless an
                    // interface's.
                    let interface = scopes.last().is_some_and(|c| c.interface);
                    let mut j = i + 3;
                    while matches!(ident(j), Some("final")) {
                        j += 1;
                    }
                    while ident(j) == Some("java") || ident(j) == Some("lang") {
                        j += 2;
                    }
                    let string = ident(j) == Some("String")
                        && (sym(j + 1) == Some('[') || sym(j + 1) == Some('.') || ident(j + 1).is_some() && sym(j + 2) == Some('['))
                        && !(j..after(i + 2)).any(|k| sym(k) == Some(','));
                    if is_static && (is_public || interface) && string && !scopes.is_empty() {
                        let class = fqn(&scopes, &package);
                        scopes.last_mut().unwrap().has_main = true;
                        let at = toks[i + 1].1;
                        marks.push(MainMark { line: at, end: at, class, of_class: false });
                        body = Some((marks.len() - 1, None));
                    }
                    (is_public, is_static) = (false, false);
                    i += 2;
                    continue;
                }
                "val" | "var" => pending = None,
                "fun" if kotlin => {
                    pending = None;
                    let mut j = i + 1;
                    // A type parameter list or a receiver makes it no main.
                    if ident(j) == Some("main") && sym(j + 1) == Some('(') {
                        let end = after(j + 1);
                        let parameters = j + 2..end.saturating_sub(1);
                        let none = parameters.is_empty();
                        let words: Vec<&str> = parameters.clone().filter_map(ident).collect();
                        let array = words.len() == 3 && words[1..] == ["Array", "String"] && !parameters.clone().any(|k| sym(k) == Some(','));
                        let vararg = words.len() == 3 && words[0] == "vararg" && words[2] == "String";
                        let holder = match scopes.last() {
                            None if depth == 0 => Some(None),
                            Some(s) if s.object && jvm_static && depth == s.depth => {
                                // A companion's is its class's.
                                let upto = scopes.len() - s.companion as usize;
                                Some(Some(fqn(&scopes[..upto], &package)))
                            }
                            _ => None,
                        };
                        if let Some(class) = holder.filter(|_| none || array || vararg) {
                            let at = toks[j].1;
                            with_arguments |= !none;
                            if none {
                                without_arguments.push(marks.len());
                            }
                            if class.is_none() {
                                top_level.push(marks.len());
                            }
                            marks.push(MainMark { line: at, end: at, class: class.unwrap_or_default(), of_class: false });
                            // Its end: the body's brace, or for `= …` the line.
                            if sym(end) != Some('=') {
                                body = Some((marks.len() - 1, None));
                            }
                        }
                        j = end;
                        i = j;
                        jvm_static = false;
                        continue;
                    }
                    jvm_static = false;
                }
                _ => {}
            },
            _ => {}
        }
        i += 1;
    }
    let file_class = jvm_name.unwrap_or_else(|| {
        let stem = file.rsplit(['/', '\\']).next().unwrap_or(file).trim_end_matches(".kt");
        let mut chars = stem.chars().map(|c| if c.is_alphanumeric() || c == '_' || c == '$' { c } else { '_' });
        let capital: String = chars.next().map(|c| c.to_uppercase().collect()).unwrap_or_default();
        format!("{capital}{}Kt", chars.collect::<String>())
    });
    for ix in top_level {
        marks[ix].class = if package.is_empty() { file_class.clone() } else { format!("{package}.{file_class}") };
    }
    if with_arguments {
        let mut ix = 0;
        marks.retain(|_| {
            ix += 1;
            !without_arguments.contains(&(ix - 1))
        });
    }
    marks.sort_by_key(|m| (m.line, !m.of_class));
    marks
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(file: &str, text: &str) -> Vec<(u32, u32, String, bool)> {
        find_mains(file, text).into_iter().map(|m| (m.line, m.end, m.class, m.of_class)).collect()
    }

    #[test]
    fn java_mains() {
        let text = "package a.b;\n\npublic class Main {\n    public static void main(String[] args) {\n        System.out.println(\"}\");\n    }\n\n    static class Inner {\n        static public void main(final String... args) {}\n    }\n}\n";
        assert_eq!(
            found("/p/Main.java", text),
            vec![(2, 10, "a.b.Main".into(), true), (3, 5, "a.b.Main".into(), false), (7, 9, "a.b.Main$Inner".into(), true), (8, 8, "a.b.Main$Inner".into(), false)]
        );
        // An interface's is public without saying so.
        assert_eq!(found("I.java", "interface I {\n static void main(java.lang.String a[]) {}\n}").len(), 2);
        for not in [
            "class A { static void main(String[] a) {} }",
            "class A { public void main(String[] a) {} }",
            "class A { public static void main() {} }",
            "class A { public static void main(int[] a) {} }",
            "class A { public static void main(String a) {} }",
            "class A { public static void main(String[] a, int b) {} }",
            "// public static void main(String[] a)\nclass A {}",
        ] {
            assert!(found("A.java", not).is_empty(), "{not}");
        }
        assert_eq!(find_mains("R.java", "record R(int a) {\n public static void main(String[] a) {}\n}")[0].label(), "R.main()");
    }

    #[test]
    fn kotlin_mains() {
        assert_eq!(found("/p/my-app.kt", "package a\n\nfun main() {\n    println()\n}\n"), vec![(2, 4, "a.My_appKt".into(), false)]);
        assert_eq!(found("utils.kt", "fun main(args: Array<String>) = run(args)\n"), vec![(0, 0, "UtilsKt".into(), false)]);
        assert_eq!(found("A.kt", "@file:JvmName(\"Tool\")\npackage p\nsuspend fun main(vararg args: String) {}\n")[0].2, "p.Tool");
        // With arguments wins.
        assert_eq!(found("A.kt", "fun main() {}\nfun main(args: Array<String>) {}\n").iter().map(|m| m.0).collect::<Vec<_>>(), vec![1]);
        assert_eq!(found("A.kt", "object App {\n    @JvmStatic\n    fun main(args: Array<String>) {}\n}\n")[0].2, "App");
        assert_eq!(found("A.kt", "class A {\n    companion object {\n        @JvmStatic fun main() {}\n    }\n}\n")[0].2, "A");
        for not in ["class A { fun main() {} }", "object A { fun main() {} }", "fun String.main() {}", "fun <T> main() {}", "fun main(x: Int) {}", "fun outer() {\n fun main() {}\n}", "val main = 1"] {
            assert!(found("A.kt", not).is_empty(), "{not}");
        }
        // A class without a body doesn't hold what follows it.
        assert_eq!(found("A.kt", "class Marker

fun main() {\n}\n")[0].2, "AKt");
    }

    #[test]
    fn the_main_at_a_line() {
        let marks = find_mains("Main.java", "public class Main {\n    public static void main(String[] a) {\n    }\n    int x;\n}\n");
        assert!(!main_at(&marks, 2).unwrap().of_class);
        assert!(main_at(&marks, 3).unwrap().of_class);
        assert_eq!(main_at(&marks, 9).unwrap().line, 0);
    }
}
