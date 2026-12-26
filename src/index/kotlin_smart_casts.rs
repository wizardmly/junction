//! Where Kotlin uses a value as what a check made it, painted light green
//! (IntelliJ's `KotlinExpressionsSmartcastSemanticAnalyzer`): the `user`
//! of `user.name` after `if (user != null)`, the `state` of `state.topics`
//! in an `is Success` branch. Only a value a member or extension is taken
//! from is looked at, and only when that couldn't be done without the
//! check: what can't be told isn't painted.

use std::collections::HashMap;
use std::ops::Range;

use tree_sitter::Node;

use super::kotlin_types::{self, class_name};
use super::lang::Lang;
use super::nav;
use super::store::ProjectIndex;
use super::symbols::{self, EXTENDS, Symbol};
use super::smart_cast;

/// What a nullable value, or any value, can be asked without a check.
const OF_ANY: &[&str] = &[
    "also", "apply", "contentEquals", "contentHashCode", "contentToString", "equals", "hashCode", "isNullOrBlank", "isNullOrEmpty",
    "let", "orEmpty", "plus", "run", "takeIf", "takeUnless", "to", "toString",
];

/// The ranges of the Kotlin `text` that are smart cast where they are used.
/// `index` gives the project's for one of them at a time, None to give up.
pub fn smart_casts<'i, G: std::ops::Deref<Target = ProjectIndex>>(index: &(dyn Fn() -> Option<G> + 'i), text: &str) -> Option<Vec<Range<usize>>> {
    let mut out = Vec::new();
    if !smart_cast::has_checks(text) {
        return Some(out);
    }
    let Some(tree) = symbols::parse(Lang::Kotlin, text) else { return Some(out) };
    // One value is used again and again under the same check: its types
    // are asked once, by the function or lambda it is in.
    let mut known: HashMap<(usize, &str, smart_cast::Cast), Option<(String, String)>> = HashMap::new();
    let mut nodes = vec![(tree.root_node(), 0)];
    while let Some((node, scope)) = nodes.pop() {
        let scope = if matches!(node.kind(), "function_declaration" | "lambda_literal" | "when_entry" | "class_declaration") { node.start_byte() } else { scope };
        let mut cursor = node.walk();
        nodes.extend(node.named_children(&mut cursor).map(|child| (child, scope)));
        let Some((receiver, member)) = member_access(node) else { continue };
        let range = receiver.byte_range();
        if text[range.clone()].ends_with("!!") {
            continue;
        }
        // Most values were never checked: no types are asked for them.
        let Some(told) = smart_cast::told(&tree, text, range.clone()) else { continue };
        let index = index()?;
        let types = known.entry((scope, &text[range.clone()], told)).or_insert_with(|| kotlin_types::smart_cast_at(&index, text, range.clone()));
        let Some((cast, declared)) = types else { continue };
        let safe = text[range.end..member.start].trim_start().starts_with("?.");
        if needed(&index, declared, cast, &text[member], safe) {
            out.push(range);
        }
    }
    out.sort_by_key(|r| r.start);
    Some(out)
}

/// The receiver and the member's name of `a.b` or `a?.b`.
fn member_access(node: Node) -> Option<(Node, Range<usize>)> {
    if node.kind() != "navigation_expression" {
        return None;
    }
    let (receiver, suffix) = (node.named_child(0)?, node.named_child(1)?);
    let name = suffix.named_child(0).filter(|n| n.kind() == "simple_identifier")?;
    Some((receiver, name.byte_range()))
}

/// Whether `member` couldn't be taken from a `declared` value the way it
/// is written.
fn needed(index: &ProjectIndex, declared: &str, cast: &str, member: &str, safe: bool) -> bool {
    // `.` on what may be null.
    if declared.ends_with('?') && !cast.ends_with('?') && !safe && !OF_ANY.contains(&member) && !takes_null(index, member) {
        return true;
    }
    let (declared, cast) = (class_name(declared), class_name(cast));
    if declared == cast {
        return false;
    }
    match declared.as_str() {
        "Any" => !OF_ANY.contains(&member),
        _ => has(index, &cast, member) && !has(index, &declared, member),
    }
}

/// Whether some extension named `member` is written for what may be null,
/// or for anything at all.
fn takes_null(index: &ProjectIndex, member: &str) -> bool {
    index.symbols_named(member).any(|(path, _, symbol)| {
        let Some(on) = extended(symbol) else { return false };
        // The index keeps no `?`: the declaration's line has it.
        on == "*" || index.read_text(path).is_some_and(|text| text.lines().nth(symbol.line as usize).is_some_and(|line| line.contains(&format!("?.{member}")) || line.contains(&format!("?.`{member}`"))))
    })
}

/// The receiver a Kotlin extension is written for: `Iterable<*>`, `*`.
fn extended(symbol: &Symbol) -> Option<&str> {
    symbol.supers.first().filter(|s| s.starts_with(EXTENDS))?;
    symbol.detail.as_deref()?.split(' ').find_map(|w| w.strip_prefix("on:"))
}

/// Whether the class `ty`, or one above it, has `member`, or an extension
/// is written for one of them.
fn has(index: &ProjectIndex, ty: &str, member: &str) -> bool {
    let supers = nav::with_supers(index, ty.to_owned());
    // A Java getter or setter is a property in Kotlin.
    let mut capitalized = member.to_owned();
    if let Some(first) = capitalized.get_mut(..1) {
        first.make_ascii_uppercase();
    }
    let accessors = [format!("get{capitalized}"), format!("set{capitalized}")];
    let java = accessors.iter().any(|name| index.symbols_named(name).any(|(path, _, s)| path.ends_with(".java") && supers.iter().any(|o| nav::owned_by(s.container.as_deref(), o))));
    java || index.symbols_named(member).any(|(_, _, symbol)| match extended(symbol) {
        Some(on) => {
            let on = on.trim_start_matches(':').split('<').next().unwrap_or_default();
            on != "*" && supers.iter().any(|o| o.rsplit('.').next() == Some(on))
        }
        None => supers.iter().any(|o| nav::owned_by(symbol.container.as_deref(), o)),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::index::nav::tests::project;

    /// The painted values, in order.
    fn painted(body: &str) -> Vec<String> {
        let model = "package demo\n\nclass User(val name: String, val friend: User?)\n\nfun User?.shown() = 1\nfun User.greet() = 1\n\nsealed interface State {\n    data object Loading : State {\n        fun spin() = 1\n    }\n    class Success(val users: List<User>) : State {\n        fun first() = 1\n    }\n    fun id() = 1\n}\n";
        let java = "package demo;\n\npublic class Label extends View {\n    public String getText() { return \"\"; }\n}\n";
        let view = "package demo;\n\npublic class View {\n    public void show() {}\n}\n";
        let text = format!("package demo\n\n{body}\n");
        let (dir, index) = project(&[("Model.kt", model), ("demo/Label.java", java), ("demo/View.java", view), ("Use.kt", &text)]);
        let found = smart_casts(&|| Some(&index), &text).unwrap();
        std::fs::remove_dir_all(&dir).ok();
        found.into_iter().map(|r| text[r].to_owned()).collect()
    }

    #[test]
    fn after_a_check_for_null() {
        assert_eq!(painted("fun f(user: User?) {\n    if (user != null) println(user.name)\n}"), ["user"]);
        assert_eq!(painted("fun f(user: User?) {\n    user ?: return\n    user.greet()\n    println(\"${user.name}\")\n}"), ["user", "user"]);
        // Nothing needed: a safe call, an extension for null, what every value has, an argument.
        assert_eq!(painted("fun f(user: User?) {\n    if (user != null) {\n        user?.name\n        user.shown()\n        user.toString()\n        user.let { it }\n        println(user)\n    }\n}"), Vec::<String>::new());
        // Never checked, or not null to begin with.
        assert_eq!(painted("fun f(user: User?, other: User) {\n    user?.name\n    if (other != null) other.name\n}"), Vec::<String>::new());
    }

    #[test]
    fn after_a_check_for_a_type() {
        assert_eq!(painted("fun f(state: State) {\n    when (state) {\n        is State.Success -> state.users\n        is State.Loading -> state.id()\n    }\n}"), ["state"]);
        assert_eq!(painted("fun f(x: Any) {\n    if (x is User) x.name\n    if (x is User) x.hashCode()\n}"), ["x"]);
        // A Java getter read as a property; what the declared class has needs no cast.
        assert_eq!(painted("fun f(view: View) {\n    if (view is Label) {\n        view.text\n        view.show()\n    }\n}"), ["view"]);
    }
}
