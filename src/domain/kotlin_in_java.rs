//! How Java sees a Kotlin declaration (the compiler's `JvmAbi` and light
//! classes): a property as its accessors, Kotlin's types as Java's
//! (`KotlinToJavaTypeMap`), written as IntelliJ shows them:
//! `setTopics(List<Topic> value)`.

use super::overrides::{Member, MemberKind};

/// The getter of the property `name`: `title` → `getTitle`, `isRead` as it
/// is.
pub fn getter(name: &str) -> String {
    if starts_with_is(name) { name.to_owned() } else { format!("get{}", capitalized(name)) }
}

/// The setter of the property `name`: `title` → `setTitle`, `isRead` →
/// `setRead`.
pub fn setter(name: &str) -> String {
    format!("set{}", if starts_with_is(name) { name[2..].to_owned() } else { capitalized(name) })
}

fn starts_with_is(name: &str) -> bool {
    name.strip_prefix("is").is_some_and(|rest| rest.chars().next().is_some_and(|c| !c.is_ascii_lowercase()))
}

fn capitalized(name: &str) -> String {
    let mut chars = name.chars();
    chars.next().map(|c| c.to_ascii_uppercase().to_string() + chars.as_str()).unwrap_or_default()
}

/// The class Java finds the top level of a Kotlin file in, by the file's
/// name: `topicUtils.kt` → `TopicUtilsKt`.
pub fn facade(path: &str) -> Option<String> {
    let stem = path.rsplit(['/', '\\']).next()?.strip_suffix(".kt")?;
    let name: String = stem.chars().map(|c| if c.is_alphanumeric() || c == '_' || c == '$' { c } else { '_' }).collect();
    Some(format!("{}Kt", capitalized(&name)))
}

const PRIMITIVES: &[(&str, &str, &str)] = &[
    ("Int", "int", "Integer"),
    ("Long", "long", "Long"),
    ("Short", "short", "Short"),
    ("Byte", "byte", "Byte"),
    ("Double", "double", "Double"),
    ("Float", "float", "Float"),
    ("Char", "char", "Character"),
    ("Boolean", "boolean", "Boolean"),
];

const CLASSES: &[(&str, &str)] = &[
    ("Any", "Object"),
    ("Nothing", "Void"),
    ("MutableList", "List"),
    ("MutableSet", "Set"),
    ("MutableMap", "Map"),
    ("MutableCollection", "Collection"),
    ("MutableIterable", "Iterable"),
    ("MutableIterator", "Iterator"),
    ("MutableListIterator", "ListIterator"),
    ("MutableMap.MutableEntry", "Map.Entry"),
];

/// Classes whose last type argument Java's callers may give a subclass of
/// (`out T`).
const PRODUCERS: &[&str] = &["Collection", "Iterable", "Iterator", "List", "ListIterator", "Set", "Map", "Map.Entry", "Sequence", "Flow", "StateFlow", "SharedFlow", "Lazy"];

/// Where a type stands.
#[derive(Clone, Copy, PartialEq)]
enum Place {
    Returned,
    Parameter,
    /// A primitive is boxed there.
    Argument,
}

/// The Kotlin type `ty` as Java shows what returns it.
pub fn returned(ty: &str) -> String {
    java(ty, Place::Returned, &[])
}

/// As Java shows a parameter of the type: with the wildcards that Kotlin's
/// `in` and `out` give it, for arguments of a type that is `open`.
pub fn parameter(ty: &str, open: &[String]) -> String {
    java(ty, Place::Parameter, open)
}

fn java(ty: &str, place: Place, open: &[String]) -> String {
    let mut ty = ty.trim();
    while let Some(rest) = ty.strip_prefix('@') {
        // `@Composable () -> Unit`.
        let name = rest.find(|c: char| !(c.is_alphanumeric() || matches!(c, '_' | '.'))).unwrap_or(rest.len());
        let after = &rest[name..];
        ty = if after.starts_with('(') { after.split_once(')').map_or("", |(_, t)| t).trim_start() } else { after.trim_start() };
    }
    let nullable = ty.ends_with('?');
    let boxed = nullable || place == Place::Argument;
    if nullable && split(ty, "->").len() == 1 {
        ty = ty.trim_end_matches('?').trim_end();
    }
    if let Some(inner) = ty.strip_prefix('(').and_then(|t| t.strip_suffix(')')).filter(|t| closes(t)) {
        return java(inner, place, open);
    }
    let written = split(ty, "->");
    if written.len() > 1 {
        return function(ty, written[0], place, open);
    }
    if let Some((_, primitive, class)) = PRIMITIVES.iter().find(|(kotlin, _, _)| *kotlin == ty) {
        return if boxed { class } else { primitive }.to_string();
    }
    if let Some((_, primitive, _)) = PRIMITIVES.iter().find(|(kotlin, _, _)| ty.strip_suffix("Array") == Some(kotlin)) {
        return format!("{primitive}[]");
    }
    if ty == "Unit" && !boxed && place == Place::Returned {
        return "void".to_owned();
    }
    let Some((class, args)) = ty.split_once('<').and_then(|(class, args)| Some((class.trim_end(), args.strip_suffix('>')?))) else {
        return class_of(ty).to_owned();
    };
    let args = split(args, ",");
    if class == "Array" {
        let item = args[0].trim();
        let item = item.strip_prefix("out ").or(item.strip_prefix("in ")).unwrap_or(item);
        return format!("{}[]", if item == "*" { "Object".to_owned() } else { java(item, Place::Argument, open) });
    }
    let class = class_of(class);
    let producer = PRODUCERS.contains(&class) && !ty.starts_with("Mutable");
    let last = args.len() - 1;
    let args = args.iter().enumerate().map(|(i, arg)| {
        let arg = arg.trim();
        match arg.split_once(' ') {
            _ if arg == "*" => "?".to_owned(),
            Some(("out", ty)) => format!("? extends {}", java(ty, Place::Argument, &[])),
            Some(("in", ty)) => format!("? super {}", java(ty, Place::Argument, &[])),
            _ if place == Place::Parameter && producer && i == last && is_open(arg, open) => format!("? extends {}", java(arg, Place::Argument, &[])),
            _ => java(arg, Place::Argument, &[]),
        }
    });
    format!("{class}<{}>", args.collect::<Vec<_>>().join(", "))
}

/// `suspend A.(B) -> C` as `Function2<? super A, ? super B, C>`.
fn function(ty: &str, takes: &str, place: Place, open: &[String]) -> String {
    let returns = ty[takes.len() + 2..].trim();
    let takes = takes.trim();
    let (suspend, takes) = takes.strip_prefix("suspend ").map_or((false, takes), |t| (true, t.trim_start()));
    // The receiver comes before the last parentheses.
    let mut depth = 0;
    let at = takes
        .char_indices()
        .rev()
        .find(|(_, c)| {
            depth += matches!(c, ')') as i32 - matches!(c, '(') as i32;
            *c == '(' && depth == 0
        })
        .map_or(0, |(i, _)| i);
    let mut params: Vec<&str> = takes[..at].trim_end().strip_suffix('.').into_iter().collect();
    let list = takes[at..].trim_start_matches('(').trim_end().strip_suffix(')').unwrap_or_default();
    params.extend(split(list, ",").into_iter().map(str::trim).filter(|p| !p.is_empty()).map(|p| match split(p, ": ")[..] {
        [name, _, ..] => p[name.len() + 2..].trim(),
        _ => p,
    }));
    let wild = place == Place::Parameter;
    let taken = |ty: &str| if wild { format!("? super {}", java(ty, Place::Argument, &[])) } else { java(ty, Place::Argument, &[]) };
    let mut args: Vec<String> = params.iter().map(|p| taken(p)).collect();
    if suspend {
        args.push(format!("{}Continuation<{}>", if wild { "? super " } else { "" }, taken(returns)));
        args.push(if wild { "? extends Object" } else { "Object" }.to_owned());
    } else {
        let extends = if wild && is_open(returns, open) { "? extends " } else { "" };
        args.push(format!("{extends}{}", java(returns, Place::Argument, &[])));
    }
    format!("Function{}<{}>", args.len() - 1, args.join(", "))
}

fn class_of(class: &str) -> &str {
    CLASSES.iter().find(|(kotlin, _)| *kotlin == class).map_or(class, |(_, java)| java)
}

/// Whether a value of another class can be one of the type `ty`: what is
/// told by the type's name alone.
fn is_open(ty: &str, open: &[String]) -> bool {
    let ty = ty.trim().trim_end_matches('?');
    matches!(ty, "Any" | "CharSequence" | "Number" | "Throwable" | "Exception") || open.iter().any(|o| o == ty)
}

/// The Kotlin parameters `(topic: Topic, vararg n: Int = ...)` as Java
/// shows them, `(Topic topic, int... n)`, each with whether it can be left
/// out.
pub fn parameters(list: &str, open: &[String]) -> Vec<(String, bool)> {
    let list = list.trim().strip_prefix('(').and_then(|l| l.strip_suffix(')')).unwrap_or(list);
    let written = split(list, ",").into_iter().map(str::trim).filter(|p| !p.is_empty());
    let one = |p: &str| {
        let (p, default) = p.strip_suffix(" = ...").map_or((p, false), |p| (p, true));
        let (p, vararg) = p.strip_prefix("vararg ").map_or((p, false), |p| (p, true));
        let (name, ty) = p.split_once(':')?;
        let ty = parameter(ty, open);
        Some((format!("{ty}{} {}", if vararg { "..." } else { "" }, name.trim()), default))
    };
    written.filter_map(one).collect()
}

/// A Kotlin member as a Java class overrides it: a property by its
/// accessors. None of a `suspend` function, whose signature Java can't
/// be given, nor of a property that doesn't say its type.
pub fn override_members(m: &Member) -> Vec<Member> {
    if m.keep.iter().any(|k| k == "suspend") {
        return Vec::new();
    }
    let visibility = if m.keep.iter().any(|k| k == "protected") { "protected" } else { "public" };
    // Its own type parameters, which take a subclass of their bound.
    let mut open: Vec<String> = Vec::new();
    let generics = m.keep.iter().filter_map(|k| k.strip_prefix('<')?.strip_suffix('>')).map(|list| {
        open.extend(split(list, ",").into_iter().map(|p| p.split(':').next().unwrap_or(p).trim().trim_start_matches("reified ").to_owned()));
        let one = |p: &str| {
            let (name, bound) = p.split_once(':').map_or((p.trim(), ""), |(n, b)| (n.trim(), b.trim()));
            let name = name.trim_start_matches("reified ");
            if matches!(bound, "" | "Any" | "Any?") { name.to_owned() } else { format!("{name} extends {}", returned(&format!("{bound}?"))) }
        };
        format!("<{}>", split(list, ",").into_iter().map(one).collect::<Vec<_>>().join(", "))
    });
    let keep: Vec<String> = std::iter::once(visibility.to_owned()).chain(generics).collect();
    let java = |name: String, params: Vec<String>, ty: String| Member { name, params, ty: Some(ty), kind: MemberKind::Fun, keep: keep.clone(), through: None, ..m.clone() };
    if m.kind == MemberKind::Fun {
        let params = parameters(&format!("({})", m.params.join(", ")), &open).into_iter().map(|(p, _)| p).collect();
        return vec![java(m.name.clone(), params, m.ty.as_deref().map_or_else(|| "void".to_owned(), returned))];
    }
    let Some(ty) = m.ty.as_deref() else { return Vec::new() };
    let mut out = vec![java(getter(&m.name), Vec::new(), returned(ty))];
    if m.kind == MemberKind::Var {
        out.push(java(setter(&m.name), vec![format!("{} value", parameter(ty, &[]))], "void".to_owned()));
    }
    out
}

/// `text` at each `by` outside of brackets.
fn split<'a>(text: &'a str, by: &str) -> Vec<&'a str> {
    let mut out = Vec::new();
    let (mut depth, mut from) = (0, 0);
    let mut before = ' ';
    for (i, c) in text.char_indices() {
        if depth == 0 && i >= from && text[i..].starts_with(by) {
            out.push(&text[from..i]);
            from = i + by.len();
        }
        match c {
            '(' | '<' | '[' => depth += 1,
            '>' if before == '-' => {}
            ')' | '>' | ']' => depth -= 1,
            _ => {}
        }
        before = c;
    }
    out.push(&text[from..]);
    out
}

/// Whether every parenthesis `text` closes is opened in it.
fn closes(text: &str) -> bool {
    let mut depth = 0;
    text.chars().all(|c| {
        depth += (c == '(') as i32 - (c == ')') as i32;
        depth >= 0
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accessors() {
        let both = |name: &str| (getter(name), setter(name));
        assert_eq!(both("title"), ("getTitle".into(), "setTitle".into()));
        assert_eq!(both("isRead"), ("isRead".into(), "setRead".into()));
        assert_eq!(both("issue"), ("getIssue".into(), "setIssue".into()));
        assert_eq!(both("is1"), ("is1".into(), "set1".into()));
        assert_eq!(both("uRL"), ("getURL".into(), "setURL".into()));
        assert_eq!(facade("app/src/topicUtils.kt").as_deref(), Some("TopicUtilsKt"));
        assert_eq!(facade("a/topic.ext.kt").as_deref(), Some("Topic_extKt"));
        assert_eq!(facade("a/Topic.java"), None);
    }

    #[test]
    fn types() {
        for (kotlin, java) in [
            ("Int", "int"),
            ("Int?", "Integer"),
            ("Unit", "void"),
            ("Any?", "Object"),
            ("String?", "String"),
            ("IntArray", "int[]"),
            ("Array<Int>", "Integer[]"),
            ("Array<out Topic>", "Topic[]"),
            ("MutableList<Int>", "List<Integer>"),
            ("Map<String, List<Topic?>>", "Map<String, List<Topic>>"),
            ("MutableMap.MutableEntry<K, V>", "Map.Entry<K, V>"),
            ("Class<*>", "Class<?>"),
            ("Comparator<in T>", "Comparator<? super T>"),
            ("(Int) -> Unit", "Function1<Integer, Unit>"),
            ("((topic: Topic, Int) -> Unit)?", "Function2<Topic, Integer, Unit>"),
            ("@Composable () -> Unit", "Function0<Unit>"),
            ("(Int) -> (String) -> Unit", "Function1<Integer, Function1<String, Unit>>"),
            ("(Int) -> String?", "Function1<Integer, String>"),
        ] {
            assert_eq!(returned(kotlin), java, "{kotlin}");
        }
        let open = ["T".to_owned()];
        for (kotlin, java) in [
            ("List<T>", "List<? extends T>"),
            ("MutableList<T>", "List<T>"),
            ("List<Topic>", "List<Topic>"),
            ("(Topic) -> T", "Function1<? super Topic, ? extends T>"),
            ("(Topic) -> Unit", "Function1<? super Topic, Unit>"),
            ("RowScope.(Int) -> Unit", "Function2<? super RowScope, ? super Integer, Unit>"),
            ("suspend () -> Unit", "Function1<? super Continuation<? super Unit>, ? extends Object>"),
        ] {
            assert_eq!(parameter(kotlin, &open), java, "{kotlin}");
        }
    }

    #[test]
    fn parameter_lists() {
        let of = |list: &str| parameters(list, &[]);
        assert_eq!(of("()"), []);
        assert_eq!(of("(topic: Topic?, vararg n: Int, f: (Int, Int) -> Unit = ...)"), [("Topic topic".to_owned(), false), ("int... n".to_owned(), false), ("Function2<? super Integer, ? super Integer, Unit> f".to_owned(), true)]);
    }
}
