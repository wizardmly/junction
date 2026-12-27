//! How Kotlin sees a Java member: its getters and setters as properties
//! (the compiler's `propertyNameByGetMethodName`) and its types as Kotlin's
//! (`JavaToKotlinClassMap`), written as IntelliJ shows them: `String!`,
//! `(Mutable)List<String!>!`.

use super::overrides::{Member, escaped};

/// The property the getter `getter` is in Kotlin: `getText` → `text`,
/// `getURL` → `url`, `isDirty` → `isDirty`; None when it isn't one's name.
pub fn property(getter: &str) -> Option<String> {
    let of = |prefix: &str| getter.strip_prefix(prefix).filter(|rest| !rest.starts_with(|c: char| c.is_ascii_lowercase() || c.is_ascii_digit()) && !rest.is_empty());
    if of("is").is_some() {
        return Some(getter.to_owned());
    }
    Some(decapitalized(of("get")?))
}

/// `Text` → `text`, `URL` → `url`, `URLConnection` → `urlConnection`.
fn decapitalized(name: &str) -> String {
    let upper = name.chars().take_while(char::is_ascii_uppercase).count();
    match upper {
        0 | 1 => name[..upper].to_ascii_lowercase() + &name[upper..],
        // The last capital starts the second word.
        n if n < name.len() => name[..n - 1].to_ascii_lowercase() + &name[n - 1..],
        _ => name.to_ascii_lowercase(),
    }
}

/// The setter going with `getter`: `getText` → `setText`, `isDirty` →
/// `setDirty`.
pub fn setter(getter: &str) -> String {
    format!("set{}", getter.strip_prefix("get").or(getter.strip_prefix("is")).unwrap_or(getter))
}

/// The getters that would be the property `name`: `url` → `getUrl`,
/// `getURL`.
pub fn getters(name: &str) -> Vec<String> {
    if property(name).as_deref() == Some(name) {
        return vec![name.to_owned()];
    }
    let lower = name.chars().take_while(char::is_ascii_lowercase).count();
    (0..=lower)
        .map(|n| format!("get{}{}", name[..n].to_ascii_uppercase(), &name[n..]))
        // `urlConnection`: the word's own capital follows `URL`.
        .filter(|getter| property(getter).as_deref() == Some(name))
        .collect()
}

/// Getters Kotlin has as methods though they look like properties'
/// (IntelliJ's `NotPropertiesService`), by class.
pub fn is_not_property(class: &str, getter: &str) -> bool {
    match class {
        "Socket" | "URLConnection" => matches!(getter, "getInputStream" | "getOutputStream"),
        "AtomicInteger" | "AtomicLong" => matches!(getter, "getAndIncrement" | "getAndDecrement" | "getAcquire" | "getOpaque" | "getPlain"),
        "ByteBuffer" => matches!(getter, "getChar" | "getDouble" | "getFloat" | "getInt" | "getLong" | "getShort"),
        _ => false,
    }
}

/// What a Java declaration's annotations say of null.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Null {
    #[default]
    Unsaid,
    Never,
    Allowed,
}

impl Null {
    /// By an annotation's name: `@Nullable`, `@androidx.annotation.NonNull`.
    pub fn of(annotation: &str) -> Null {
        let name = annotation.trim_start_matches('@');
        let name = name.split('(').next().unwrap_or(name).trim();
        match name.rsplit('.').next().unwrap_or(name) {
            "NonNull" | "NotNull" | "Nonnull" | "RecentlyNonNull" => Null::Never,
            "Nullable" | "CheckForNull" | "RecentlyNullable" => Null::Allowed,
            _ => Null::Unsaid,
        }
    }

    fn mark(self) -> &'static str {
        match self {
            Null::Unsaid => "!",
            Null::Never => "",
            Null::Allowed => "?",
        }
    }
}

const PRIMITIVES: &[(&str, &str)] =
    &[("int", "Int"), ("long", "Long"), ("short", "Short"), ("byte", "Byte"), ("double", "Double"), ("float", "Float"), ("char", "Char"), ("boolean", "Boolean")];

/// The Java type `ty` as IntelliJ shows it in Kotlin code.
pub fn shown_type(ty: &str, null: Null) -> String {
    let ty = unannotated(ty);
    if ty == "void" {
        return "Unit".to_owned();
    }
    match primitive(&ty) {
        Some(kotlin) => kotlin.to_owned(),
        None => format!("{}{}", reference(&ty, true), null.mark()),
    }
}

/// The Java type `ty` as Kotlin code writes it, for what is inferred from
/// it: `MutableList<String>`.
pub fn plain_type(ty: &str) -> String {
    let ty = unannotated(ty);
    if ty == "void" {
        return "Unit".to_owned();
    }
    primitive(&ty).map_or_else(|| reference(&ty, false), str::to_owned)
}

/// The Java parameter `final @Nullable Type name` as IntelliJ shows it in
/// Kotlin code: `name: Type?`, its other annotations before it. An
/// annotation's element stays as it is.
pub fn parameter(p: &str) -> String {
    if p.ends_with(')') || p.contains("() ") {
        return p.to_owned();
    }
    let (mut rest, mut null, mut before) = (p.trim(), Null::Unsaid, String::new());
    loop {
        if let Some(after) = rest.strip_prefix("final ") {
            rest = after.trim_start();
            continue;
        }
        let Some(name) = rest.strip_prefix('@').map(|r| r.find(|c: char| !(c.is_alphanumeric() || matches!(c, '_' | '.'))).map_or(rest.len(), |i| i + 1)) else { break };
        let end = if rest[name..].starts_with('(') { rest[name..].find(')').map_or(rest.len(), |i| name + i + 1) } else { name };
        match Null::of(&rest[..name]) {
            Null::Unsaid => before.push_str(&format!("@{} ", rest[1..name].rsplit('.').next().unwrap_or_default())),
            said => null = said,
        }
        rest = rest[end..].trim_start();
    }
    let Some((ty, name)) = rest.rsplit_once(char::is_whitespace) else { return p.to_owned() };
    match ty.trim_end().strip_suffix("...") {
        Some(item) => format!("{before}vararg {name}: {}", shown_type(item.trim_end(), null)),
        None => format!("{before}{name}: {}", shown_type(ty, null)),
    }
}

/// A Java member as a Kotlin class overrides it, with IntelliJ's K2
/// signatures: `annotations` are those of its declaration, which say
/// whether it returns null.
pub fn override_member(m: Member, annotations: &[String]) -> Member {
    let null = annotations.iter().map(|a| Null::of(a)).find(|n| *n != Null::Unsaid).unwrap_or_default();
    let ty = m.ty.as_deref().filter(|t| *t != "void").map(|t| override_type(t, null));
    let params = m
        .params
        .iter()
        .map(|p| {
            let p = written(&parameter(p));
            // Its annotations are left out, as their imports would be.
            let mut p = p.as_str();
            while p.starts_with('@') {
                p = p.split_once(' ').map_or("", |(_, rest)| rest);
            }
            let (vararg, p) = p.strip_prefix("vararg ").map_or(("", p), |rest| ("vararg ", rest));
            let Some((name, ty)) = p.split_once(": ") else { return p.to_owned() };
            format!("{vararg}{}: {ty}", escaped(name))
        })
        .collect();
    // Visibility is inherited; a method's own type parameters stay.
    let keep = m.keep.iter().filter_map(|k| k.strip_prefix('<')?.strip_suffix('>')).map(|list| format!("<{}>", split(list).into_iter().map(type_parameter).collect::<Vec<_>>().join(", "))).collect();
    Member { params, ty, keep, throws: None, through: None, ..m }
}

/// The Java type `ty` as an override writes it: what IntelliJ shows as
/// `(Mutable)List<String!>!` is `List<String?>?`.
pub fn override_type(ty: &str, null: Null) -> String {
    written(&shown_type(ty, null))
}

fn written(shown: &str) -> String {
    shown.replace("(Mutable)Map.(Mutable)Entry", "Map.Entry").replace("(Mutable)", "").replace("(out) ", "out ").replace('!', "?")
}

/// `T extends Base` as `T : Base?`; unbounded, it may be null too.
fn type_parameter(p: &str) -> String {
    let (name, bound) = p.split_once(" extends ").map_or((p.trim(), "Object"), |(name, bound)| (name.trim(), bound.split('&').next().unwrap_or(bound).trim()));
    format!("{name} : {}", override_type(bound, Null::Unsaid))
}

fn primitive(ty: &str) -> Option<&'static str> {
    PRIMITIVES.iter().find(|(java, _)| *java == ty).map(|(_, kotlin)| *kotlin)
}

/// `ty` without its annotations, on one line.
fn unannotated(ty: &str) -> String {
    let words = ty.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut out = String::with_capacity(words.len());
    let mut rest = words.as_str();
    while let Some(at) = rest.find('@') {
        out.push_str(&rest[..at]);
        let name = rest[at + 1..].find(|c: char| !(c.is_alphanumeric() || matches!(c, '_' | '.'))).map_or(rest.len(), |i| at + 1 + i);
        rest = &rest[name..];
        if rest.starts_with('(') {
            rest = rest.split_once(')').map_or("", |(_, after)| after);
        }
        rest = rest.trim_start();
    }
    out.push_str(rest);
    out.trim().to_owned()
}

/// `ty`, no primitive; as `flexible` as IntelliJ shows it, but for its own
/// `!`.
fn reference(ty: &str, flexible: bool) -> String {
    let inner = |ty: &str| if flexible { shown_type(ty, Null::Unsaid) } else { plain_type(ty) };
    if let Some(item) = ty.strip_suffix("[]").map(str::trim_end) {
        return match primitive(item) {
            Some(kotlin) => format!("{kotlin}Array"),
            None if flexible => format!("Array<(out) {}>", inner(item)),
            None => format!("Array<{}>", inner(item)),
        };
    }
    let (name, arguments) = match ty.find('<').filter(|_| ty.ends_with('>')) {
        Some(open) => (ty[..open].trim_end(), split(&ty[open + 1..ty.len() - 1])),
        None => (ty, Vec::new()),
    };
    // Without its package.
    let from: usize = name.split('.').take_while(|s| name.contains('.') && s.starts_with(|c: char| c.is_ascii_lowercase())).map(|s| s.len() + 1).sum();
    let name = name.get(from..).filter(|n| !n.is_empty()).unwrap_or(name);
    let name = match name {
        "Object" => "Any".to_owned(),
        "Integer" => "Int".to_owned(),
        "Character" => "Char".to_owned(),
        "Map.Entry" if flexible => "(Mutable)Map.(Mutable)Entry".to_owned(),
        "Map.Entry" => "MutableMap.MutableEntry".to_owned(),
        "Iterable" | "Iterator" | "ListIterator" | "Collection" | "List" | "Set" | "Map" => format!("{}{name}", if flexible { "(Mutable)" } else { "Mutable" }),
        _ => name.to_owned(),
    };
    if arguments.is_empty() {
        return name;
    }
    let argument = |a: &str| match a.strip_prefix('?').map(str::trim_start) {
        // One that isn't known, in a type that was inferred.
        Some("") if flexible => "*".to_owned(),
        Some("") => "?".to_owned(),
        Some(bound) => match bound.strip_prefix("super ") {
            Some(ty) => format!("in {}", inner(ty)),
            None => format!("out {}", inner(bound.trim_start_matches("extends "))),
        },
        None => inner(a),
    };
    format!("{name}<{}>", arguments.into_iter().map(argument).collect::<Vec<_>>().join(", "))
}

/// `K, List<V>` at its top-level commas.
fn split(list: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let (mut depth, mut from) = (0, 0);
    for (i, c) in list.char_indices() {
        match c {
            '<' => depth += 1,
            '>' => depth -= 1,
            ',' if depth == 0 => {
                out.push(list[from..i].trim());
                from = i + 1;
            }
            _ => {}
        }
    }
    out.push(list[from..].trim());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn getters_are_properties() {
        let of = |getter: &str| property(getter).unwrap_or_default();
        assert_eq!(["getText", "getURL", "getURLConnection", "getX", "isDirty", "getÄrger"].map(of), ["text", "url", "urlConnection", "x", "isDirty", "Ärger"]);
        assert_eq!(["get", "getaway", "is", "issue", "text", "get1"].map(of), [""; 6]);
        assert_eq!(["getText", "isDirty"].map(setter), ["setText", "setDirty"]);
        assert_eq!(getters("text"), ["getText", "getTEXT"]);
        assert_eq!(getters("url"), ["getUrl", "getURL"]);
        assert!(getters("urlConnection").contains(&"getURLConnection".to_owned()));
        assert_eq!(getters("isDirty"), ["isDirty"]);
        assert!(getters("Text").is_empty());
    }

    #[test]
    fn parameters_as_kotlins() {
        assert_eq!(parameter("Context context"), "context: Context!");
        assert_eq!(parameter("final @androidx.annotation.NonNull Map<String, Integer> map"), "map: (Mutable)Map<String!, Int!>");
        assert_eq!(parameter("@StringRes int id"), "@StringRes id: Int");
        assert_eq!(parameter("@IntRange(from = 0) @Nullable Object... args"), "@IntRange vararg args: Any?");
        assert_eq!(parameter("String value() default \"\""), "String value() default \"\"");
    }

    #[test]
    fn types_as_kotlins() {
        let shown = |ty: &str| shown_type(ty, Null::Unsaid);
        assert_eq!(["void", "int", "Integer", "String", "java.net.URL", "int[]", "String[]"].map(shown), ["Unit", "Int", "Int!", "String!", "URL!", "IntArray!", "Array<(out) String!>!"]);
        assert_eq!(shown("java.util.List<String>"), "(Mutable)List<String!>!");
        assert_eq!(shown("Map<String, ? extends Object>"), "(Mutable)Map<String!, out Any!>!");
        assert_eq!(shown("Class<?>"), "Class<*>!");
        assert_eq!(shown("Comparator<? super T>"), "Comparator<in T!>!");
        assert_eq!(shown("View.OnClickListener"), "View.OnClickListener!");
        assert_eq!(shown_type("@NonNull String", Null::Never), "String");
        assert_eq!(shown_type("List<String>", Null::Allowed), "(Mutable)List<String!>?");
        assert_eq!(["List<String>", "int[]", "Integer", "Map<K, List<V>>", "Class<?>"].map(plain_type), ["MutableList<String>", "IntArray", "Int", "MutableMap<K, MutableList<V>>", "Class<?>"]);
    }
}
