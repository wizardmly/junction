//! The text of Kotlin's "Create function" from a call, as the Kotlin
//! plugin's `createFromUsage` writes it: parameter names taken from the
//! arguments or their types, and a `TODO` body.

/// Stdlib and everyday DSL functions never offered for creation: without
/// the stdlib indexed they look unresolved.
const WELL_KNOWN: &[&str] = &[
    "also", "apply", "arrayOf", "async", "buildList", "buildMap", "buildSet", "buildString", "check", "checkNotNull", "coroutineScope", "delay", "emptyList", "emptyMap", "emptySet", "error", "flow", "flowOf", "launch", "lazy", "let", "listOf", "listOfNotNull", "mapOf", "maxOf", "minOf", "mutableListOf", "mutableMapOf", "mutableSetOf", "mutableStateOf", "print", "println", "readln", "remember", "repeat", "require", "requireNotNull", "run", "runBlocking", "runCatching", "sequence", "sequenceOf", "setOf", "synchronized", "takeIf", "takeUnless", "use", "with", "withContext",
];

pub fn is_well_known(name: &str) -> bool {
    WELL_KNOWN.contains(&name)
}

/// Kotlin's hard keywords, which need backticks as names.
const KEYWORDS: &[&str] = &["as", "break", "class", "continue", "do", "else", "false", "for", "fun", "if", "in", "interface", "is", "null", "object", "package", "return", "super", "this", "throw", "true", "try", "typealias", "typeof", "val", "var", "when", "while"];

pub fn is_keyword(word: &str) -> bool {
    KEYWORDS.contains(&word)
}

fn is_name(word: &str) -> bool {
    word.starts_with(|c: char| c.is_alphabetic() || c == '_') && word.chars().all(|c| c.is_alphanumeric() || c == '_')
}

/// A name from an argument that is a plain name or ends a `a.b.name` chain.
fn name_in(argument: &str) -> Option<&str> {
    let last = argument.rsplit('.').next()?.trim_end_matches("!!");
    let chain = argument.split('.').all(|p| is_name(p.trim_end_matches(['?', '!'])));
    (chain && is_name(last) && !KEYWORDS.contains(&last) && last.starts_with(char::is_lowercase)).then_some(last)
}

/// A name for a value of type `ty`: `Int` → `i`, `Callback` → `callback`.
fn name_for_type(ty: &str) -> String {
    let ty = ty.trim().trim_end_matches('?');
    if ty.starts_with('(') || ty.contains("->") {
        return "function".to_owned();
    }
    let class = ty.split('<').next().unwrap_or(ty);
    let class = class.rsplit('.').next().unwrap_or(class);
    match class {
        "Int" => "i",
        "Long" => "l",
        "Short" => "sh",
        "Byte" => "b",
        "Boolean" => "b",
        "Double" => "d",
        "Float" => "fl",
        "Char" => "c",
        "Class" | "KClass" => "klass",
        "Any" | "Nothing" => "any",
        _ => {
            let mut chars = class.chars();
            return chars.next().map(|c| c.to_lowercase().chain(chars).collect()).unwrap_or_else(|| "p".to_owned());
        }
    }
    .to_owned()
}

/// Each argument's parameter name (its own name when written, the name it
/// passes, or one from its type), numbered apart: `string, string2`.
pub fn parameter_names(arguments: &[(Option<&str>, &str, &str)]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for (named, argument, ty) in arguments {
        let base = named.map(str::to_owned).or_else(|| name_in(argument).map(str::to_owned)).unwrap_or_else(|| name_for_type(ty));
        let mut name = base.clone();
        let mut n = 2;
        while out.iter().any(|o| o.trim_matches('`') == name) {
            name = format!("{base}{n}");
            n += 1;
        }
        out.push(if KEYWORDS.contains(&name.as_str()) { format!("`{name}`") } else { name });
    }
    out
}

/// What the new function looks like.
pub struct Declaration<'a> {
    pub private: bool,
    /// An extension's receiver type.
    pub receiver: Option<&'a str>,
    pub name: &'a str,
    /// Names and types.
    pub parameters: &'a [(String, String)],
    /// None for `Unit`.
    pub returns: Option<&'a str>,
}

pub const BODY: &str = "TODO(\"Not yet implemented\")";

/// The declaration's lines, without indentation before the first.
pub fn declaration(d: &Declaration, indent: &str, unit: &str) -> String {
    let private = if d.private { "private " } else { "" };
    let receiver = d.receiver.map_or_else(String::new, |r| if r.contains("->") { format!("({r}).") } else { format!("{r}.") });
    let parameters: Vec<String> = d.parameters.iter().map(|(n, t)| format!("{n}: {t}")).collect();
    let returns = d.returns.map_or_else(String::new, |r| format!(": {r}"));
    format!("{private}fun {receiver}{}({}){returns} {{\n{indent}{unit}{BODY}\n{indent}}}", d.name, parameters.join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_parameters_after_arguments_and_types() {
        let names = parameter_names(&[
            (Some("count"), "3", "Int"),
            (None, "callback", "Callback"),
            (None, "\"a\"", "String"),
            (None, "\"b\"", "String"),
            (None, "1", "Int"),
            (None, "state.title", "String"),
            (None, "Foo()", "Foo?"),
            (None, "Item::class", "KClass<Item>"),
            (None, "{ }", "() -> Unit"),
            (None, "true", "Boolean"),
        ]);
        assert_eq!(names, ["count", "callback", "string", "string2", "i", "title", "foo", "klass", "function", "b"]);
        assert_eq!(parameter_names(&[(Some("when"), "1", "Int")]), ["`when`"]);
    }

    #[test]
    fn writes_the_declaration() {
        let params = vec![("i".to_owned(), "Int".to_owned())];
        let d = Declaration { private: true, receiver: Some("List<String>"), name: "foo", parameters: &params, returns: Some("Int") };
        assert_eq!(declaration(&d, "    ", "    "), "private fun List<String>.foo(i: Int): Int {\n        TODO(\"Not yet implemented\")\n    }");
    }
}
