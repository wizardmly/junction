//! What Kotlin's data flow knows of a value at a place, by the syntax
//! tree: `user` isn't null in `if (user != null) { … }`, nor after
//! `user ?: return`; `state` is a `Success` after `state as Success`.
//! Only values that can't change in between are cast (Kotlin's "stable
//! values"): when in doubt, there is no cast.

use super::symbols::NodeAt;
use std::ops::Range;

use tree_sitter::{Node, Tree};

use super::lang::Lang;
use super::{locals, symbols};

/// What an expression is known to be where it stands.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub(super) struct Cast {
    pub not_null: bool,
    /// The type it was checked for or cast to.
    pub ty: Option<String>,
}

/// What is known of the `name` or `a.b` at `range`. `member` tells
/// whether the property whose name ends at an offset always gives the
/// same value.
pub(super) fn at(tree: &Tree, text: &str, range: Range<usize>, member: &dyn Fn(usize) -> bool) -> Cast {
    let nothing = Cast::default();
    // Most names were never checked.
    let Some((path, mut facts)) = checks(tree, text, range.clone()) else { return nothing };
    let root = &path[0];
    let local = if root.0 == "it" { None } else { locals::resolve(Lang::Kotlin, text, root.1) };
    let same = |f: &Fact| {
        let of_this = |at: usize| text[..at].trim_end().ends_with("this.");
        // `this.name` isn't looked for among the locals.
        let member = local.as_ref().is_none_or(|l| l.member);
        if of_this(f.at) || of_this(root.1) { member } else { locals::resolve(Lang::Kotlin, text, f.at).map(|l| l.decl) == local.as_ref().map(|l| l.decl) }
    };
    let kept = match &local {
        Some(local) => stability(tree, text, local.decl),
        // A lambda's `it` is a parameter.
        None if root.0 == "it" => Stability::Stable,
        None if member(root.2) => Stability::Stable,
        None => Stability::Unstable,
    };
    if kept == Stability::Unstable || !path[1..].iter().all(|s| member(s.2)) {
        return nothing;
    }
    if kept == Stability::Variable {
        let assigned = assignments(tree.root_node(), text, &root.0);
        facts.retain(|f| !assigned.iter().any(|a| f.end <= *a && *a < range.start || f.repeated.iter().any(|r| r.contains(a))));
        // Changed by a lambda, at any time.
        if assigned.iter().any(|a| in_lambda(tree, *a, local.as_ref().map_or(0, |l| l.decl))) {
            return nothing;
        }
    }
    facts.retain(same);
    Cast { not_null: facts.iter().any(|f| f.not_null), ty: facts.into_iter().find_map(|f| f.ty) }
}

/// The names of the `name` or `a.b` at `range` and what the checks before
/// it tell of them, whether or not the value could change since; None when
/// there is no such check.
#[allow(clippy::type_complexity)]
fn checks(tree: &Tree, text: &str, range: Range<usize>) -> Option<(Vec<(String, usize, usize)>, Vec<Fact>)> {
    let node = tree.root_node().named_descendant_for_byte_range(range.start, range.end).filter(|n| name_range(*n, text) == range)?;
    let path = path(node, text)?;
    let written = path.iter().map(|s| s.0.as_str()).collect::<Vec<_>>().join(".");
    let flow = Flow { text, name: path.last().map(|s| s.0.clone()).unwrap_or_default() };
    let mut facts = flow.before(node);
    facts.retain(|f| f.path == written);
    (!facts.is_empty()).then_some((path, facts))
}

/// What the checks before the `name` or `a.b` at `range` say of it, for
/// telling cheaply which values are worth a closer look; None when nothing
/// checks it.
pub(super) fn told(tree: &Tree, text: &str, range: Range<usize>) -> Option<Cast> {
    let (_, facts) = checks(tree, text, range)?;
    Some(Cast { not_null: facts.iter().any(|f| f.not_null), ty: facts.into_iter().find_map(|f| f.ty) })
}

/// Whether `text` checks anything for null, or for a type.
pub(super) fn has_checks(text: &str) -> bool {
    const SIGNS: &[&str] = &["null", " is ", "!is ", " as ", " as? ", "?:", "!!", "?.", "isNullOr", "NotNull", "when ("];
    SIGNS.iter().any(|s| super::file_facts::contains(text, s))
}

/// Whether the property declared at `decl` of its class always gives the
/// same value.
pub(super) fn is_stable(text: &str, decl: usize) -> bool {
    symbols::parse(Lang::Kotlin, text).is_some_and(|tree| stability(&tree, text, decl) == Stability::Stable)
}

/// How a value can change.
#[derive(PartialEq, Eq)]
enum Stability {
    Stable,
    /// A local `var`: as long as it isn't assigned.
    Variable,
    Unstable,
}

/// Something known once `end` is passed.
struct Fact {
    /// `a.b`, without `this.`, `?` and `!!`.
    path: String,
    /// Where the first name of it is.
    at: usize,
    not_null: bool,
    ty: Option<String>,
    end: usize,
    /// The loops and lambdas between it and the place asked about, whose
    /// code may run again.
    repeated: Vec<Range<usize>>,
}

/// Where `node` is, without the `$` of a string template's name.
fn name_range(node: Node, text: &str) -> Range<usize> {
    node.start_byte() + usize::from(text[node.byte_range()].starts_with('$'))..node.end_byte()
}

/// The names of `a.b.c` with where each starts and ends; None when it
/// isn't such a chain.
fn path(node: Node, text: &str) -> Option<Vec<(String, usize, usize)>> {
    match node.kind() {
        "simple_identifier" | "interpolated_identifier" => {
            let at = name_range(node, text);
            Some(vec![(text[at.clone()].to_owned(), at.start, at.end)])
        }
        "parenthesized_expression" => path(node.named_child(0)?, text),
        "postfix_expression" if text[node.byte_range()].ends_with("!!") => path(node.named_child(0)?, text),
        "navigation_expression" => {
            let (receiver, suffix) = (node.named_child(0)?, node.named_child(1)?);
            let name = suffix.named_child(0).filter(|n| n.kind() == "simple_identifier")?;
            let mut out = if receiver.kind() == "this_expression" { Vec::new() } else { path(receiver, text)? };
            out.push((text[name.byte_range()].to_owned(), name.start_byte(), name.end_byte()));
            Some(out)
        }
        _ => None,
    }
}

fn children(node: Node) -> Vec<Node> {
    let mut cursor = node.walk();
    node.children(&mut cursor).collect()
}

fn named(node: Node) -> Vec<Node> {
    let mut cursor = node.walk();
    node.named_children(&mut cursor).collect()
}

fn has(node: Node, kind: &str) -> bool {
    children(node).iter().any(|c| c.kind() == kind)
}

fn conditions(entry: Node) -> Vec<Node> {
    named(entry).into_iter().filter(|c| c.kind() == "when_condition").collect()
}

struct Flow<'a> {
    text: &'a str,
    /// The last name of what is asked about: other checks aren't looked into.
    name: String,
}

impl Flow<'_> {
    fn source(&self, node: Node) -> &str {
        &self.text[node.byte_range()]
    }

    /// What is known where `node` stands, the nearest first.
    fn before(&self, node: Node) -> Vec<Fact> {
        let mut out: Vec<Fact> = Vec::new();
        let mut repeated: Vec<Range<usize>> = Vec::new();
        let mut node = node;
        while let Some(parent) = node.parent() {
            let mut found = Vec::new();
            match parent.kind() {
                "conjunction_expression" | "disjunction_expression" if parent.named_child(1) == Some(node) => {
                    self.implied(parent.named_child(0), parent.kind() == "conjunction_expression", &mut found);
                }
                "if_expression" if node.kind() == "control_structure_body" => {
                    let yes = parent.child_by_field_name("consequence") == Some(node);
                    self.implied(parent.child_by_field_name("condition"), yes, &mut found);
                }
                "while_statement" if node.kind() == "control_structure_body" => {
                    repeated.push(parent.byte_range());
                    self.implied(parent.named_child(0), true, &mut found);
                }
                "for_statement" | "do_while_statement" => repeated.push(parent.byte_range()),
                "lambda_literal" | "anonymous_function" | "function_declaration" => {
                    // Another lambda's own `it`.
                    if parent.kind() == "lambda_literal" && self.name == "it" {
                        break;
                    }
                    repeated.push(parent.byte_range());
                }
                "when_entry" => self.entered(parent, node, &mut found),
                "statements" => {
                    let before: Vec<Node> = named(parent).into_iter().take_while(|s| s.end_byte() <= node.start_byte()).collect();
                    before.into_iter().rev().for_each(|s| self.after(s, &mut found));
                }
                _ => {}
            }
            out.extend(found.into_iter().map(|f| Fact { repeated: repeated.clone(), ..f }));
            node = parent;
        }
        out
    }

    /// What is known in the body (or a later condition) of a `when`'s
    /// `entry`: its condition, and none of those before.
    fn entered(&self, entry: Node, within: Node, out: &mut Vec<Fact>) {
        let Some(when) = entry.parent() else { return };
        let subject = self.subject(when);
        if within.kind() == "control_structure_body"
            && let [only] = conditions(entry)[..]
        {
            self.matched(subject, only, true, out);
        }
        for earlier in named(when).into_iter().filter(|e| e.kind() == "when_entry" && e.end_byte() <= entry.start_byte()) {
            for condition in conditions(earlier) {
                self.matched(subject, condition, false, out);
            }
        }
    }

    /// What a `when` looks at: `x` in `when (x)`, `y` in `when (val y = x)`.
    fn subject<'t>(&self, when: Node<'t>) -> Option<Node<'t>> {
        let subject = named(when).into_iter().find(|n| n.kind() == "when_subject")?;
        let first = subject.named_child(0)?;
        if first.kind() == "variable_declaration" { first.named_child(0) } else { Some(first) }
    }

    fn matched(&self, subject: Option<Node>, condition: Node, holds: bool, out: &mut Vec<Fact>) {
        let Some(test) = condition.named_child(0) else { return };
        let Some(subject) = subject else { return self.implied(Some(test), holds, out) };
        match test.kind() {
            "null_literal" if !holds => self.not_null(subject, condition.end_byte(), out),
            "type_test" => {
                let negated = has(test, "!") || self.source(test).starts_with('!');
                if let Some(ty) = named(test).last().filter(|_| holds != negated) {
                    self.is(subject, *ty, condition.end_byte(), out);
                }
            }
            k if holds && k.ends_with("_literal") && k != "null_literal" => self.not_null(subject, condition.end_byte(), out),
            _ => {}
        }
    }

    /// What `condition` being true (or false) tells.
    fn implied(&self, condition: Option<Node>, truth: bool, out: &mut Vec<Fact>) {
        let Some(node) = condition else { return };
        let end = node.end_byte();
        match node.kind() {
            "parenthesized_expression" => self.implied(node.named_child(0), truth, out),
            "prefix_expression" if self.source(node).starts_with('!') => self.implied(node.named_child(0), !truth, out),
            "conjunction_expression" if truth => named(node).into_iter().for_each(|n| self.implied(Some(n), true, out)),
            "disjunction_expression" if !truth => named(node).into_iter().for_each(|n| self.implied(Some(n), false, out)),
            // The left is looked at either way.
            "conjunction_expression" | "disjunction_expression" => self.evaluated(node, out),
            "equality_expression" => {
                let (Some(left), Some(right)) = (node.named_child(0), node.named_child(1)) else { return };
                let equal = has(node, "==") || has(node, "===");
                for (side, other) in [(left, right), (right, left)] {
                    let constant = other.kind().ends_with("_literal");
                    if other.kind() == "null_literal" && equal != truth || other.kind() != "null_literal" && constant && equal && truth {
                        self.not_null(side, end, out);
                    }
                }
            }
            "check_expression" => {
                let negated = has(node, "!is") || has(node, "!");
                if (has(node, "is") || has(node, "!is")) && truth != negated
                    && let (Some(value), Some(ty)) = (node.named_child(0), node.named_child(1))
                {
                    self.is(value, ty, end, out);
                }
            }
            "call_expression" => {
                // Their contracts: false only for something there.
                if !truth
                    && let Some(callee) = node.named_child(0).filter(|c| c.kind() == "navigation_expression")
                    && matches!(callee.named_child(1).and_then(|s| s.named_child(0)).map(|n| self.source(n)), Some("isNullOrEmpty" | "isNullOrBlank"))
                    && let Some(receiver) = callee.named_child(0)
                {
                    self.not_null(receiver, end, out);
                }
                self.evaluated(node, out);
            }
            _ => self.evaluated(node, out),
        }
    }

    /// What is known once `statement` is past.
    fn after(&self, statement: Node, out: &mut Vec<Fact>) {
        // Nothing in it about what is asked.
        if !self.source(statement).contains(&self.name) {
            return;
        }
        match statement.kind() {
            "if_expression" => {
                let condition = statement.child_by_field_name("condition");
                let leaves = |field: &str| statement.child_by_field_name(field).is_some_and(|b| self.leaves(b));
                if leaves("consequence") {
                    self.implied(condition, false, out);
                } else if leaves("alternative") {
                    self.implied(condition, true, out);
                } else if let Some(condition) = condition {
                    self.evaluated(condition, out);
                }
            }
            "when_expression" => {
                let subject = self.subject(statement);
                for entry in named(statement).into_iter().filter(|e| e.kind() == "when_entry") {
                    if named(entry).last().is_some_and(|b| self.leaves(*b)) {
                        conditions(entry).into_iter().for_each(|c| self.matched(subject, c, false, out));
                    }
                }
            }
            _ => self.evaluated(statement, out),
        }
    }

    /// Whether control doesn't get past `node`.
    fn leaves(&self, node: Node) -> bool {
        match node.kind() {
            "jump_expression" => true,
            "control_structure_body" | "statements" => named(node).last().is_some_and(|n| self.leaves(*n)),
            "if_expression" => ["consequence", "alternative"].iter().all(|f| node.child_by_field_name(f).is_some_and(|b| self.leaves(b))),
            "call_expression" => matches!(node.named_child(0).map(|c| self.source(c)), Some("error" | "TODO" | "exitProcess")),
            _ => false,
        }
    }

    /// What is known because `node` was evaluated: `x!!`, `x as T`,
    /// `x ?: return`, `requireNotNull(x)` in what always runs of it.
    fn evaluated(&self, node: Node, out: &mut Vec<Fact>) {
        let end = node.end_byte();
        match node.kind() {
            "lambda_literal" | "anonymous_function" | "function_declaration" | "class_declaration" | "object_declaration" | "object_literal" | "for_statement" | "while_statement"
            | "do_while_statement" | "try_expression" | "if_expression" | "when_expression" => {}
            "conjunction_expression" | "disjunction_expression" => node.named_child(0).into_iter().for_each(|n| self.evaluated(n, out)),
            "elvis_expression" => {
                let (Some(left), Some(right)) = (node.named_child(0), node.named_child(1)) else { return };
                self.evaluated(left, out);
                if self.leaves(right) {
                    self.not_null(left, end, out);
                }
            }
            "postfix_expression" if self.source(node).ends_with("!!") => {
                let Some(value) = node.named_child(0) else { return };
                self.evaluated(value, out);
                self.not_null(value, end, out);
            }
            "as_expression" => {
                let (Some(value), Some(ty)) = (node.named_child(0), node.named_child(1)) else { return };
                self.evaluated(value, out);
                if has(node, "as") {
                    self.is(value, ty, end, out);
                }
            }
            "call_expression" => {
                let Some(callee) = node.named_child(0) else { return };
                let arguments: Vec<Node> = named(node).into_iter().filter(|n| n.kind() == "call_suffix").flat_map(named).filter(|n| n.kind() == "value_arguments").flat_map(named).collect();
                let value = arguments.first().and_then(|a| a.named_child(0));
                match self.source(callee) {
                    "requireNotNull" | "checkNotNull" => value.into_iter().for_each(|v| self.not_null(v, end, out)),
                    "require" | "check" => self.implied(value, true, out),
                    _ => {}
                }
                self.evaluated(callee, out);
                // `a?.f(b!!)` may not get to its arguments.
                if !self.source(callee).contains("?.") {
                    arguments.into_iter().for_each(|a| self.evaluated(a, out));
                }
            }
            _ => named(node).into_iter().for_each(|n| self.evaluated(n, out)),
        }
    }

    /// `value` isn't null; so neither is `a` when it is `a?.b`.
    fn not_null(&self, value: Node, end: usize, out: &mut Vec<Fact>) {
        self.known(value, None, true, end, out);
        let mut value = value;
        loop {
            match value.kind() {
                "parenthesized_expression" => {}
                "call_expression" => {}
                "as_expression" if has(value, "as?") => {
                    // `x as? T ?: return`.
                    if let (Some(inner), Some(ty)) = (value.named_child(0), value.named_child(1)) {
                        self.is(inner, ty, end, out);
                    }
                    return;
                }
                "navigation_expression" => {
                    let safe = value.named_child(1).is_some_and(|s| has(s, "?."));
                    if let Some(receiver) = value.named_child(0).filter(|_| safe) {
                        self.known(receiver, None, true, end, out);
                    } else {
                        return;
                    }
                }
                _ => return,
            }
            let Some(inner) = value.named_child(0) else { return };
            value = inner;
        }
    }

    /// `value` is a `ty`.
    fn is(&self, value: Node, ty: Node, end: usize, out: &mut Vec<Fact>) {
        let written = self.source(ty).split_whitespace().collect::<Vec<_>>().join(" ");
        let nullable = written.ends_with('?');
        self.known(value, Some(written), !nullable, end, out);
        if !nullable {
            self.not_null(value, end, out);
        }
    }

    fn known(&self, value: Node, ty: Option<String>, not_null: bool, end: usize, out: &mut Vec<Fact>) {
        let Some(path) = path(value, self.text) else { return };
        if path.last().is_none_or(|l| l.0 != self.name) {
            return;
        }
        let at = path[0].1;
        out.push(Fact { path: path.into_iter().map(|s| s.0).collect::<Vec<_>>().join("."), at, not_null, ty, end, repeated: Vec::new() });
    }
}

/// How the local or the property declared at `decl` can change.
fn stability(tree: &Tree, text: &str, decl: usize) -> Stability {
    let mut node = tree.root_node().node_at(decl, decl);
    while let Some(n) = node {
        let var = || symbols::binding_keyword(n, text) == Some("var");
        match n.kind() {
            "class_parameter" => return if var() || is_open(n, text) { Stability::Unstable } else { Stability::Stable },
            "parameter" | "lambda_parameters" | "for_statement" | "catch_block" | "when_subject" => return Stability::Stable,
            "property_declaration" => {
                let member = n.parent().is_none_or(|p| p.kind() != "statements");
                let computed = has(n, "property_delegate") || has(n, "getter") || n.next_named_sibling().is_some_and(|s| s.kind() == "getter");
                return match () {
                    _ if computed || member && (var() || is_open(n, text)) => Stability::Unstable,
                    _ if var() => Stability::Variable,
                    _ => Stability::Stable,
                };
            }
            _ => node = n.parent(),
        }
    }
    Stability::Unstable
}

/// Whether a subclass may give the property `node` another value.
fn is_open(node: Node, text: &str) -> bool {
    if has_modifier(node, text, "open") || has_modifier(node, text, "abstract") {
        return true;
    }
    let class = std::iter::successors(node.parent(), |n| n.parent()).find(|n| matches!(n.kind(), "class_declaration" | "object_declaration" | "object_literal" | "companion_object"));
    let Some(class) = class.filter(|c| c.kind() == "class_declaration") else { return false };
    let extended = ["open", "abstract", "sealed"].iter().any(|m| has_modifier(class, text, m));
    has(class, "interface") || extended && has_modifier(node, text, "override") && !has_modifier(node, text, "final")
}

fn has_modifier(node: Node, text: &str, modifier: &str) -> bool {
    children(node).iter().any(|c| c.kind() == "modifiers" && text[c.byte_range()].split_whitespace().any(|w| w == modifier))
}

/// Where `name` is given another value.
fn assignments(root: Node, text: &str, name: &str) -> Vec<usize> {
    let mut out = Vec::new();
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        if !text[node.byte_range()].contains(name) {
            continue;
        }
        let target = match node.kind() {
            "assignment" => node.named_child(0),
            "postfix_expression" | "prefix_expression" if has(node, "++") || has(node, "--") => node.named_child(0),
            _ => None,
        };
        if target.is_some_and(|t| text[t.byte_range()].trim() == name) {
            out.push(node.start_byte());
        }
        stack.extend(named(node));
    }
    out
}

/// Whether `at` is in a lambda or function opened after `decl`.
fn in_lambda(tree: &Tree, at: usize, decl: usize) -> bool {
    let mut node = tree.root_node().node_at(at, at);
    while let Some(n) = node.filter(|n| n.start_byte() > decl) {
        if matches!(n.kind(), "lambda_literal" | "anonymous_function" | "function_declaration") {
            return true;
        }
        node = n.parent();
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What is known of the `«user»` in a function's `body`.
    fn cast(body: &str) -> Cast {
        let text = format!("class Model(val held: User?, var changed: User?) {{\n    val open: User? get() = held\n    fun f(user: User?, state: State, ok: Boolean, topics: List<Topic?>) {{\n        {body}\n    }}\n}}\n");
        let start = text.find('«').unwrap();
        let end = text.find('»').unwrap() - '«'.len_utf8();
        let text = text.replace(['«', '»'], "");
        at(&symbols::parse(Lang::Kotlin, &text).unwrap(), &text, start..end, &|end| text[..end].ends_with("name"))
    }

    fn not_null(body: &str) -> bool {
        cast(body).not_null
    }

    #[test]
    fn conditions_tell_what_is_not_null() {
        assert!(!not_null("show(«user»)"));
        assert!(not_null("if (user != null) show(«user»)"));
        assert!(!not_null("if (user == null) show(«user»)"));
        assert!(not_null("if (user == null) log() else show(«user»)"));
        assert!(!not_null("if (user != null) log() else show(«user»)"));
        assert!(!not_null("if (user != null) log()\n        show(«user»)"));
        assert!(not_null("if (null != user) { list.forEach { show(«user») } }"));
        assert!(not_null("if (ok && user != null) show(«user»)"));
        assert!(!not_null("if (ok || user != null) show(«user»)"));
        assert!(not_null("if (!(user == null || ok)) show(«user»)"));
        assert!(not_null("val a = user != null && «user».ok"));
        assert!(not_null("val a = user == null || «user».ok"));
        assert!(!not_null("val a = user != null || «user».ok"));
        assert!(!not_null("val a = «user» != null && user.ok"));
        assert!(not_null("if (user?.name != null) show(«user»)"));
        assert!(not_null("if (user?.isActive() == true) show(«user»)"));
        assert!(!not_null("if (user?.isActive() != true) show(«user»)"));
        assert!(!not_null("if (user?.name.orEmpty() == \"\") show(«user»)"));
        assert!(not_null("if (user.isNullOrEmpty()) return\n        show(«user»)"));
        assert!(not_null("while (user != null) show(«user»)"));
        assert!(!not_null("if (state != null) show(«user»)"));
    }

    #[test]
    fn leaving_early_tells_the_rest() {
        assert!(not_null("if (user == null) return\n        show(«user»)"));
        assert!(not_null("if (user == null) {\n            log()\n            throw Error()\n        }\n        show(«user»)"));
        assert!(!not_null("if (user == null) {\n            log()\n        }\n        show(«user»)"));
        assert!(!not_null("if (user == null && ok) return\n        show(«user»)"));
        assert!(not_null("if (user == null || ok) return\n        show(«user»)"));
        assert!(not_null("user ?: return\n        show(«user»)"));
        assert!(not_null("val name = user?.name ?: return\n        show(«user»)"));
        assert!(!not_null("val name = user?.name ?: \"\"\n        show(«user»)"));
        assert!(not_null("if (user == null) return\n        show(\"$«user»\")"));
        assert!(not_null("if (user == null) return\n        show(\"${«user».name}\")"));
        assert!(not_null("if (user == null) return\n        show(ok.name + \"$«user»\")"));
        assert!(not_null("log(user!!.name)\n        show(«user»)"));
        assert!(!not_null("ok && log(user!!)\n        show(«user»)"));
        assert!(!not_null("run { user!! }\n        show(«user»)"));
        assert!(not_null("requireNotNull(user) { \"no user\" }\n        show(«user»)"));
        assert!(not_null("check(user != null)\n        show(«user»)"));
        assert!(!not_null("if (ok) {\n            user ?: return\n        }\n        show(«user»)"));
        assert!(!not_null("show(«user»)\n        user ?: return"));
    }

    #[test]
    fn a_when_tells_in_its_branches() {
        assert!(not_null("when (user) {\n            null -> log()\n            else -> show(«user»)\n        }"));
        assert!(!not_null("when (user) {\n            other -> log()\n            else -> show(«user»)\n        }"));
        assert!(not_null("when {\n            user == null -> log()\n            ok -> show(«user»)\n        }"));
        assert!(not_null("when {\n            user != null -> show(«user»)\n        }"));
        assert!(!not_null("when {\n            user != null, ok -> show(«user»)\n        }"));
        assert!(not_null("when {\n            user == null -> return\n        }\n        show(«user»)"));
        assert!(not_null("when (val u = user) {\n            null -> log()\n            else -> show(«u»)\n        }"));
        assert_eq!(cast("when (state) {\n            is Success -> show(«state»)\n        }").ty.as_deref(), Some("Success"));
        assert_eq!(cast("when (state) {\n            !is Success -> log()\n            else -> show(«state»)\n        }").ty.as_deref(), Some("Success"));
    }

    #[test]
    fn casts_tell_the_type() {
        assert_eq!(cast("if (state is Success<Topic>) show(«state»)"), Cast { not_null: true, ty: Some("Success<Topic>".into()) });
        assert_eq!(cast("state as Success\n        show(«state»)").ty.as_deref(), Some("Success"));
        assert_eq!(cast("state as? Success ?: return\n        show(«state»)").ty.as_deref(), Some("Success"));
        assert_eq!(cast("state as? Success\n        show(«state»)"), Cast::default());
        assert_eq!(cast("if (state !is Success) return\n        show(«state»)").ty.as_deref(), Some("Success"));
        assert_eq!(cast("if (state is Success?) show(«state»)"), Cast { not_null: false, ty: Some("Success?".into()) });
    }

    #[test]
    fn only_what_cannot_change_is_cast() {
        assert!(not_null("if (held != null) show(«held»)"));
        assert!(not_null("if (this.held != null) show(«held»)"));
        assert!(!not_null("if (changed != null) show(«changed»)"));
        assert!(!not_null("if (open != null) show(«open»)"));
        assert!(!not_null("if (elsewhere != null) show(«elsewhere»)"), "nothing known of it");
        assert!(not_null("if (state.name != null) show(«state.name»)"));
        assert!(!not_null("if (state.other != null) show(«state.other»)"));
        assert!(!not_null("if (state.name != null) show(«user.name»)"));
        assert!(not_null("val u = load()\n        if (u != null) show(«u»)"));
        assert!(!not_null("val u by load()\n        if (u != null) show(«u»)"));
        assert!(not_null("var u = load()\n        if (u != null) show(«u»)"));
        assert!(!not_null("var u = load()\n        if (u != null) {\n            u = load()\n            show(«u»)\n        }"));
        assert!(!not_null("var u = load()\n        if (u != null) {\n            while (ok) {\n                show(«u»)\n                u = load()\n            }\n        }"));
        assert!(!not_null("var u = load()\n        run { u = null }\n        if (u != null) show(«u»)"));
        assert!(!not_null("if (user != null) topics.forEach { user -> show(«user») }"), "another one");
        assert!(not_null("topics.forEach { if (it != null) show(«it») }"));
        assert!(!not_null("topics.forEach { if (it != null) run { show(«it») } }"), "maybe the inner lambda's");
    }

    #[test]
    fn a_property_is_stable_unless_it_is_open_or_computed() {
        let stable = |text: &str| is_stable(text, text.find("user").unwrap());
        assert!(stable("data class A(val user: User?)"));
        assert!(!stable("data class A(var user: User?)"));
        assert!(!stable("open class A(open val user: User?)"));
        assert!(stable("open class A(val user: User?)"));
        assert!(stable("data class A(override val user: User?) : B"));
        assert!(!stable("open class A(override val user: User?) : B"));
        assert!(!stable("interface A {\n    val user: User?\n}\n"));
        assert!(!stable("class A {\n    val user: User? get() = load()\n}\n"));
        assert!(!stable("class A {\n    val user: User?\n        get() = load()\n}\n"));
        assert!(!stable("class A {\n    val user by lazy { load() }\n}\n"));
        assert!(stable("class A {\n    private val user = load()\n}\n"));
        assert!(stable("object A {\n    val user: User? = load()\n}\n"));
    }
}
