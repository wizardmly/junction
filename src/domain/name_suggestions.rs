//! The names an in-place rename offers to pick from (IntelliJ's
//! `KotlinNameSuggestionProvider`): the current name and its camel-case
//! tails (`someProp` → `someProp`, `prop`), then names from the declared
//! type (`KotlinNameSuggester.suggestTypeNames`: `String` → `string`, `str`,
//! `s`, `text`; `List<User>` → `users`; `UserRepository` → `repository`,
//! `userRepository`).

/// Kotlin's hard keywords, which can't be names.
const KOTLIN_KEYWORDS: &[&str] = &[
    "as", "break", "class", "continue", "do", "else", "false", "for", "fun", "if", "in", "interface", "is", "null", "object", "package", "return", "super", "this", "throw", "true", "try", "typealias", "typeof", "val", "var", "when", "while",
];

/// `get` / `is` / `set` cut off before an upper-case letter.
fn cut_accessor_prefix(name: &str) -> &str {
    for prefix in ["get", "is", "set"] {
        if let Some(rest) = name.strip_prefix(prefix) {
            if rest.starts_with(|c: char| c.is_uppercase()) {
                return rest;
            }
        }
    }
    name
}

/// IntelliJ's `decapitalizeSmart`: `URLConnection` → `urlConnection`,
/// `URL` → `url`.
fn decapitalize(name: &str) -> String {
    let chars: Vec<char> = name.chars().collect();
    let upper = chars.iter().take_while(|c| c.is_uppercase()).count();
    let lower = match upper {
        0 => 0,
        n if n == chars.len() => n,
        1 => 1,
        n => n - 1,
    };
    chars.iter().enumerate().map(|(i, c)| if i < lower { c.to_lowercase().next().unwrap_or(*c) } else { *c }).collect()
}

/// The name a variable takes from what made its value: `getUser` → `user`,
/// `Box` → `box`; `t` where that leaves no name.
pub fn of_callee(name: &str) -> String {
    let name = decapitalize(cut_accessor_prefix(name));
    if name.is_empty() || KOTLIN_KEYWORDS.contains(&name.as_str()) {
        "t".to_owned()
    } else {
        name
    }
}

/// `getCamelNames`: the name and each tail starting at an upper-case
/// letter that follows a lower-case one, decapitalized when the name
/// starts lower-case.
fn camel_names(name: &str, keyword: &dyn Fn(&str) -> bool) -> Vec<String> {
    let lower = name.starts_with(|c: char| c.is_lowercase());
    let s = cut_accessor_prefix(name);
    let chars: Vec<char> = s.chars().collect();
    let mut out = Vec::new();
    let mut upper_before = false;
    for (i, c) in chars.iter().enumerate() {
        let upper = c.is_uppercase();
        if i == 0 || upper && !upper_before {
            let tail: String = chars[i..].iter().collect();
            let tail = if lower { decapitalize(&tail) } else { tail };
            if tail == "class" {
                out.push("clazz".to_owned());
            } else if !keyword(&tail) {
                out.push(tail);
            }
        }
        upper_before = upper;
    }
    out
}

/// `Strings.pluralize` for the usual English endings.
pub(crate) fn pluralize(word: &str) -> String {
    let lower = word.to_lowercase();
    if lower.ends_with('y') && !lower.ends_with("ay") && !lower.ends_with("ey") && !lower.ends_with("oy") && !lower.ends_with("uy") {
        return format!("{}ies", &word[..word.len() - 1]);
    }
    if ["s", "x", "z", "ch", "sh"].iter().any(|e| lower.ends_with(e)) {
        return format!("{word}es");
    }
    format!("{word}s")
}

/// `Foo` of `Foo<Bar>`, its type arguments, nullability and annotations
/// dropped; the arguments too.
fn split_type(ty: &str) -> (&str, Vec<&str>) {
    let ty = ty.trim().trim_end_matches('?').trim();
    let Some(open) = ty.find('<') else { return (ty, Vec::new()) };
    let base = ty[..open].trim();
    let inner = ty[open + 1..].strip_suffix('>').unwrap_or(&ty[open + 1..]);
    let mut args = Vec::new();
    let (mut depth, mut start) = (0i32, 0);
    for (i, c) in inner.char_indices() {
        match c {
            '<' | '(' => depth += 1,
            '>' | ')' => depth -= 1,
            ',' if depth == 0 => {
                args.push(inner[start..i].trim());
                start = i + 1;
            }
            _ => {}
        }
    }
    args.push(inner[start..].trim());
    (base, args)
}

/// Words of a class name: `UserRepository` → [User, Repository].
fn words(name: &str) -> Vec<String> {
    let chars: Vec<char> = name.chars().collect();
    let mut out: Vec<String> = Vec::new();
    for (i, c) in chars.iter().enumerate() {
        let starts = i == 0 || c.is_uppercase() && (!chars[i - 1].is_uppercase() || chars.get(i + 1).is_some_and(|n| n.is_lowercase()));
        if starts || out.is_empty() {
            out.push(c.to_string());
        } else if let Some(last) = out.last_mut() {
            last.push(*c);
        }
    }
    out
}

/// Joins words camel-case, the first decapitalized.
fn concat(chunks: &[String]) -> String {
    chunks.iter().enumerate().map(|(i, w)| if i == 0 { decapitalize(w) } else { capitalize(w) }).collect()
}

fn capitalize(word: &str) -> String {
    let mut chars = word.chars();
    chars.next().map(|c| c.to_uppercase().chain(chars).collect()).unwrap_or_default()
}

/// `suggestClassNames`: `a.Outer.BazBoo` → [boo, bazBoo, outerBazBoo].
fn class_names(qualified: &str) -> Vec<String> {
    // Package segments are lower-case; the classes start upper-case.
    let segments: Vec<&str> = qualified.split('.').skip_while(|s| s.starts_with(|c: char| c.is_lowercase()) && qualified.contains('.')).collect();
    let Some(short) = segments.last() else { return Vec::new() };
    let mut out = Vec::new();
    let chunks = words(short);
    for start in (1..chunks.len()).rev() {
        out.push(concat(&chunks[start..]));
    }
    let segments: Vec<String> = segments.iter().map(|s| s.to_string()).collect();
    for start in (0..segments.len()).rev() {
        out.push(concat(&segments[start..]));
    }
    out
}

/// `KotlinNameSuggester.suggestTypeNames` from a type as written; none for
/// primitives and `Unit` (`K2KotlinNameSuggestionProvider` skips them).
pub fn type_names(ty: &str) -> Vec<String> {
    let ty = ty.trim();
    // `@Composable () -> Unit`, `suspend () -> Unit`.
    let bare = ty.split_whitespace().filter(|w| !w.starts_with('@') && *w != "suspend").collect::<Vec<_>>().join(" ");
    if bare.contains("->") && !bare.starts_with(|c: char| c.is_alphanumeric()) || bare.starts_with('(') && bare.contains("->") {
        return ["function", "fn", "f"].map(str::to_owned).to_vec();
    }
    let (base, args) = split_type(&bare);
    let simple = base.rsplit('.').next().unwrap_or(base);
    const PRIMITIVES: &[&str] = &["Boolean", "Char", "Byte", "Short", "Int", "Long", "Float", "Double", "UByte", "UShort", "UInt", "ULong", "Unit", "boolean", "char", "byte", "short", "int", "long", "float", "double", "void"];
    if PRIMITIVES.contains(&simple) || simple.is_empty() {
        return Vec::new();
    }
    if matches!(simple, "String" | "CharSequence") {
        return ["string", "str", "s", "text"].map(str::to_owned).to_vec();
    }
    const ITERABLES: &[&str] = &[
        "Iterable", "MutableIterable", "Collection", "MutableCollection", "List", "MutableList", "ArrayList", "LinkedList", "Set", "MutableSet", "HashSet", "LinkedHashSet", "SortedSet", "TreeSet", "Array", "ImmutableList", "PersistentList", "ImmutableSet", "PersistentSet",
    ];
    const PRIMITIVE_ARRAYS: &[(&str, &str)] = &[("BooleanArray", "booleans"), ("CharArray", "chars"), ("ByteArray", "bytes"), ("ShortArray", "shorts"), ("IntArray", "ints"), ("LongArray", "longs"), ("FloatArray", "floats"), ("DoubleArray", "doubles")];
    if let Some((_, name)) = PRIMITIVE_ARRAYS.iter().find(|(a, _)| *a == simple) {
        return vec![name.to_string()];
    }
    if ITERABLES.contains(&simple) && args.len() == 1 {
        let element = split_type(args[0].trim_start_matches("out ").trim_start_matches("in ")).0;
        if element != "Any" && element != "*" && !element.is_empty() {
            let element_simple = element.rsplit('.').next().unwrap_or(element);
            if PRIMITIVES.contains(&element_simple) || matches!(element_simple, "String" | "CharSequence") {
                return vec![pluralize(&decapitalize(element_simple))];
            }
            return class_names(element).into_iter().map(|n| pluralize(&n)).collect();
        }
    }
    let names = class_names(base);
    if names.is_empty() { vec!["value".to_owned()] } else { names }
}

/// The name of a Java parameter whose own the class file doesn't keep
/// (`suggestCompiledParameterName`): `i` for an `int`, `s` for a `String`,
/// `collection` for a `Collection<E>`, `strings` for a `String[]`.
pub fn compiled_parameter(ty: &str) -> String {
    let element = ty.trim_end_matches("[]");
    let array = element.len() < ty.len();
    let class = split_type(element).0;
    let name = match class {
        "int" | "boolean" | "byte" | "char" | "long" if !array => class[..1].to_owned(),
        "double" | "float" if !array => "v".to_owned(),
        "short" if !array => "i".to_owned(),
        "Object" if !array => "o".to_owned(),
        "String" if !array => "s".to_owned(),
        "Void" if !array => "unused".to_owned(),
        _ => {
            let class = class.rsplit('.').next().unwrap_or(class);
            let class = class.strip_suffix("Impl").filter(|c| !c.is_empty()).unwrap_or(class);
            match array {
                true => decapitalize(&pluralize(class)),
                false if class.ends_with("Exception") => "e".to_owned(),
                false => decapitalize(class),
            }
        }
    };
    if super::rename::check_name("java", &name).is_ok() {
        return name;
    }
    let article = if name.starts_with(['a', 'e', 'i', 'o', 'u']) { "an" } else { "a" };
    format!("{article}{}", capitalize(&name))
}

/// The names to pick from when renaming `name` (a function, property,
/// variable or parameter) declared with type `ty`, best first.
pub fn suggest(name: &str, ty: Option<&str>, kotlin: bool) -> Vec<String> {
    let keyword = |n: &str| if kotlin { KOTLIN_KEYWORDS.contains(&n) } else { super::rename::check_name("java", n).is_err() };
    let mut out: Vec<String> = Vec::new();
    let candidates = camel_names(name, &keyword).into_iter().chain(ty.map(type_names).unwrap_or_default().into_iter().filter(|n| !keyword(n)));
    for n in candidates {
        if !n.is_empty() && !out.contains(&n) {
            out.push(n);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suggests_names_like_intellij() {
        // byReturnType.kt: `val someProp: String`.
        assert_eq!(suggest("someProp", Some("String"), true), ["someProp", "prop", "string", "str", "s", "text"]);
        assert_eq!(suggest("isSyncing", Some("StateFlow<Boolean>"), true), ["syncing", "flow", "stateFlow"]);
        assert_eq!(suggest("repo", Some("UserDataRepository"), true), ["repo", "repository", "dataRepository", "userDataRepository"]);
        assert_eq!(suggest("items", Some("List<NewsResource>"), true), ["items", "resources", "newsResources"]);
        assert_eq!(suggest("count", Some("Int"), true), ["count"]);
        assert_eq!(suggest("onClick", Some("() -> Unit"), true), ["onClick", "click", "function", "fn", "f"]);
        assert_eq!(suggest("categories", Some("Set<Category>?"), true), ["categories"]);
        assert_eq!(suggest("url", Some("URLConnection"), true), ["url", "connection", "urlConnection"]);
        assert_eq!(suggest("getName", None, false), ["name"]);
        assert_eq!(suggest("Point", None, true), ["Point"]);
    }

    #[test]
    fn names_the_parameters_of_compiled_methods() {
        for (ty, name) in [
            ("int", "i"),
            ("float", "v"),
            ("Object", "o"),
            ("String", "s"),
            ("E", "e"),
            ("Collection<? extends E>", "collection"),
            ("Map.Entry<K, V>", "entry"),
            ("String[]", "strings"),
            ("byte[][]", "bytes"),
            ("T[]", "ts"),
            ("IOException", "e"),
            ("Class<?>", "aClass"),
            ("Enum<?>", "anEnum"),
            ("URLConnection", "urlConnection"),
            ("ListImpl", "list"),
        ] {
            assert_eq!(compiled_parameter(ty), name, "{ty}");
        }
    }
}
