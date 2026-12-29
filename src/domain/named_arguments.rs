//! Kotlin named argument completion, as IntelliJ's `NamedArgumentCompletion`:
//! at the start of an argument of a call (`NiaTheme(`, `Foo(a, da`), the
//! callee's parameters not passed yet are offered as `name =`, the
//! parameter's type at the right.

use super::parameter_info::{self as pi, Call};

/// Where named arguments can be completed: the call, and the parameters
/// its arguments before the caret took already.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Site {
    pub call: Call,
    /// Names passed as `name = …` in the call's other arguments.
    pub named: Vec<String>,
    /// Arguments before the caret's passed by position.
    pub positional: usize,
}

/// The call whose argument starts at the word ending at `offset`, which
/// is all that argument holds so far (`foo(a, ba|`, not `foo(a + b|`).
pub fn site(text: &str, offset: usize) -> Option<Site> {
    let start = offset - text[..offset].chars().rev().take_while(|c| c.is_alphanumeric() || *c == '_').map(char::len_utf8).sum::<usize>();
    if !text[..start].trim_end().ends_with(['(', ',']) {
        return None;
    }
    let call = pi::call_at(text, offset, true)?;
    if call.named.is_some() || matches!(call.name.as_str(), "if" | "when" | "while" | "for" | "catch" | "this" | "super") {
        return None;
    }
    let ranges = pi::argument_ranges(text, call.open);
    let mut named = Vec::new();
    let mut positional = 0;
    for (i, range) in ranges.iter().enumerate() {
        if i == call.argument {
            continue;
        }
        match argument_name(&text[range.clone()]) {
            Some(name) => named.push(name.to_owned()),
            None if i < call.argument && !range.is_empty() => positional += 1,
            None => {}
        }
    }
    Some(Site { call, named, positional })
}

/// `name` of a `name = value` argument.
fn argument_name(arg: &str) -> Option<&str> {
    let (name, rest) = arg.split_once('=')?;
    let name = name.trim();
    (!rest.starts_with('=') && !name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || c == '_')).then_some(name)
}

/// The parameters to offer at `site`, from each overload's parameters as
/// their source writes them (`darkTheme: Boolean = false`): (name, type),
/// those already passed left out, each name once, in declaration order.
pub fn candidates(overloads: &[Vec<String>], site: &Site) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for params in overloads {
        for param in params.iter().skip(site.positional) {
            // Kotlin's `name: Type`, after any modifiers and annotations.
            let name = super::parameter_info::unannotated(param).split_once(':').map_or("", |(head, _)| head.split_whitespace().last().unwrap_or(""));
            if name.is_empty() || site.named.iter().any(|n| n == name) || out.iter().any(|(n, _)| n == name) {
                continue;
            }
            out.push((name.to_owned(), parameter_type(super::parameter_info::unannotated(param)).to_owned()));
        }
    }
    out
}

/// What picking parameter `name` puts in place of the typed word
/// `start..offset`, as IntelliJ's `NamedArgumentInsertHandler`: the text
/// and the caret's offset in it. `name = `, or only the name when an `=`
/// follows already (renaming a named argument), or `name = , ` when a
/// named argument follows without a comma; a space after a `,` right
/// before the word; a keyword name in backticks.
pub fn insertion(text: &str, start: usize, offset: usize, name: &str) -> (String, usize) {
    let name = if KOTLIN_KEYWORDS.contains(&name) { format!("`{name}`") } else { name.to_owned() };
    let after = &text[offset..];
    let next = after.trim_start();
    let (mut out, mut caret) = if next.starts_with('=') && !next.starts_with("==") {
        let len = name.len();
        (name, len)
    } else if argument_name(next.split([',', ')']).next().unwrap_or("")).is_some() {
        let head = format!("{name} = ");
        let caret = head.len();
        (if after.starts_with(char::is_whitespace) { head + "," } else { head + ", " }, caret)
    } else {
        let head = format!("{name} = ");
        let caret = head.len();
        (head, caret)
    };
    if text[..start].ends_with(',') {
        out.insert(0, ' ');
        caret += 1;
    }
    (out, caret)
}

/// Kotlin's hard keywords: a parameter named so is written in backticks.
const KOTLIN_KEYWORDS: &[&str] = &[
    "as", "break", "class", "continue", "do", "else", "false", "for", "fun", "if", "in", "interface", "is", "null", "object", "package",
    "return", "super", "this", "throw", "true", "try", "typealias", "typeof", "val", "var", "when", "while",
];

/// `Boolean` of `darkTheme: Boolean = false`: after the name's `:`, up to
/// a default value's `=` outside brackets.
fn parameter_type(param: &str) -> &str {
    let Some((_, ty)) = param.split_once(':') else { return "" };
    let bytes = ty.as_bytes();
    let mut depth = 0i32;
    for (i, &b) in bytes.iter().enumerate() {
        match b {
            b'(' | b'<' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => depth -= 1,
            b'>' if i > 0 && bytes[i - 1] != b'-' => depth -= 1,
            b'=' if depth <= 0 && !matches!(bytes.get(i + 1), Some(b'=' | b'>')) && !matches!(i.checked_sub(1).map(|p| bytes[p]), Some(b'=' | b'!' | b'<' | b'>')) => {
                return ty[..i].trim();
            }
            _ => {}
        }
    }
    ty.trim()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sites_are_argument_starts() {
        let text = "fun f() { NiaTheme(da";
        let site = site(text, text.len()).unwrap();
        assert_eq!((site.call.name.as_str(), site.positional), ("NiaTheme", 0));
        let text = "foo(1, bar = 2, ";
        let site = super::site(text, text.len()).unwrap();
        assert_eq!((site.named.clone(), site.positional), (vec!["bar".to_owned()], 1));
        // Not after an operator, a dot, or in a named argument's value.
        assert!(super::site("foo(a + b", 9).is_none());
        assert!(super::site("foo(a.b", 7).is_none());
        assert!(super::site("foo(x = y", 9).is_none());
        assert!(super::site("if (a", 5).is_none());
    }

    #[test]
    fn insertion_follows_the_surroundings() {
        let at = |text: &str| {
            let offset = text.find('|').unwrap();
            let text = text.replace('|', "");
            let start = offset - text[..offset].chars().rev().take_while(|c| c.is_alphanumeric()).count();
            let (out, caret) = insertion(&text, start, offset, "darkTheme");
            format!("{}|{}", &out[..caret], &out[caret..])
        };
        assert_eq!(at("NiaTheme(da|)"), "darkTheme = |");
        // A named argument already: its new name only.
        assert_eq!(at("NiaTheme(da| = true)"), "darkTheme|");
        // Before a named argument with no comma between.
        assert_eq!(at("NiaTheme(da| content = {})"), "darkTheme = |,");
        assert_eq!(at("NiaTheme(da|content = {})"), "darkTheme = |, ");
        // Right after a comma.
        assert_eq!(at("NiaTheme(true,da|)"), " darkTheme = |");
        assert_eq!(at("NiaTheme(true, da|)"), "darkTheme = |");
        let (out, _) = insertion("f(i", 2, 3, "in");
        assert_eq!(out, "`in` = ");
    }

    #[test]
    fn candidates_skip_passed_parameters() {
        let overloads = vec![vec![
            "darkTheme: Boolean = isSystemInDarkTheme()".to_owned(),
            "androidTheme: Boolean = false".to_owned(),
            "content: @Composable () -> Unit".to_owned(),
            "onClick: (Int) -> Unit = {}".to_owned(),
            "map: Map<String, List<Int>> = emptyMap()".to_owned(),
        ]];
        let text = "NiaTheme(true, content = {}, ";
        let site = site(text, text.len()).unwrap();
        let found = candidates(&overloads, &site);
        assert_eq!(
            found,
            vec![
                ("androidTheme".to_owned(), "Boolean".to_owned()),
                ("onClick".to_owned(), "(Int) -> Unit".to_owned()),
                ("map".to_owned(), "Map<String, List<Int>>".to_owned()),
            ]
        );
    }
}
