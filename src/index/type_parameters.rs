//! Type parameters of Java and Kotlin (`class Box<T>`, `fun <T> f(): T`,
//! `<T extends A> void m()`): declarations of their own, as in IntelliJ,
//! seen in what they are declared on. The symbol index doesn't have them;
//! [`super::locals::resolve`] asks here for a type's name.

use tree_sitter::{Node, Tree};

use super::extract_method::children;
use super::lang::Lang;
use super::locals::Local;
use super::symbols;

/// The type parameter that the name at `at` declares or uses.
pub(super) fn resolve(lang: Lang, text: &str, at: Node) -> Option<Local> {
    if !matches!(lang, Lang::Java | Lang::Kotlin) || !may_name(at) {
        return None;
    }
    let word = &text[at.byte_range()];
    let (declared, around) = declaration(lang, at, word, text)?;
    let mut same = Vec::new();
    around.iter().for_each(|n| collect(*n, word, text, &mut same));
    let uses = same.into_iter().filter(|n| n.id() != declared.id() && may_name(*n)).filter(|n| declaration(lang, *n, word, text).is_some_and(|d| d.0.id() == declared.id()));
    Some(Local { decl: declared.start_byte(), on_decl: declared.id() == at.id(), uses: uses.map(|n| n.start_byte()).collect(), member: false, type_parameter: true })
}

/// The type parameters seen at `offset` of `text`, parsed as `tree`,
/// nearest first. For completion.
pub fn visible<'t>(lang: Lang, tree: &Tree, text: &'t str, offset: usize) -> Vec<&'t str> {
    if !matches!(lang, Lang::Java | Lang::Kotlin) {
        return Vec::new();
    }
    let mut out: Vec<&str> = Vec::new();
    // What is before the caret, where it goes on there (the name being
    // typed, `a: `, `(`), else where the caret is.
    let before = text[..offset].trim_end();
    let goes_on = !text[before.len()..offset].contains('\n') && !before.ends_with(['}', ';']) || before.ends_with([':', ',', '(', '<', '=', '{', '[']);
    let place = if goes_on { before.len().saturating_sub(1) } else { offset };
    let Some(at) = tree.root_node().descendant_for_byte_range(place, place) else { return out };
    scopes(lang, true, at, text, &mut |names, _| {
        for name in names {
            let name = &text[name.byte_range()];
            // Not the one being declared.
            if !out.contains(&name) && !text[..offset].ends_with(name) {
                out.push(name);
            }
        }
        false
    });
    out
}

/// The type parameter declared at byte `at`, as Quick Documentation shows
/// it: Kotlin's `reified T : A`, Java's `<T> extends A & B`; and the line
/// that what declares it starts on.
pub(super) fn shown(lang: Lang, text: &str, at: usize) -> Option<(String, u32)> {
    let tree = symbols::parse(lang, text)?;
    let name = tree.root_node().descendant_for_byte_range(at, at + 1)?;
    let parameter = name.parent().filter(|p| p.kind() == "type_parameter")?;
    let owner = parameter.parent()?.parent()?;
    let squeeze = |n: Node| text[n.byte_range()].split_whitespace().collect::<Vec<_>>().join(" ");
    let word = &text[name.byte_range()];
    let shown = if lang == Lang::Java {
        let bound = children(parameter).into_iter().find(|c| c.kind() == "type_bound").map(|b| format!(" {}", squeeze(b))).unwrap_or_default();
        format!("<{word}>{bound}")
    } else {
        let parts = children(parameter);
        let modifiers = parts.iter().find(|c| c.kind() == "type_parameter_modifiers").map(|m| children(*m)).unwrap_or_default();
        let modifiers: String = modifiers.into_iter().filter(|m| m.kind() != "annotation").map(|m| squeeze(m) + " ").collect();
        let mut bounds: Vec<String> = parts.iter().filter(|c| c.start_byte() > name.start_byte()).map(|c| squeeze(*c)).collect();
        let constraints = children(owner).into_iter().filter(|c| c.kind() == "type_constraints").flat_map(children);
        for constraint in constraints.filter(|c| c.kind() == "type_constraint") {
            let of = children(constraint);
            if of.iter().any(|c| c.kind() == "type_identifier" && &text[c.byte_range()] == word) {
                bounds.extend(of.last().map(|b| squeeze(*b)));
            }
        }
        if bounds.is_empty() { format!("{modifiers}{word}") } else { format!("{modifiers}{word} : {}", bounds.join(", ")) }
    };
    Some((shown, owner.start_position().row as u32))
}

/// Whether the node can be a type parameter's name: a type's, not after a
/// qualifier (`a.T`) nor one itself (`T.A`), nor a class's own.
fn may_name(node: Node) -> bool {
    let Some(parent) = node.parent() else { return false };
    match (node.kind(), parent.kind()) {
        // Java's `T::new`.
        ("identifier", "method_reference") => parent.named_child(0) == Some(node),
        ("identifier", "type_parameter") => true,
        ("type_identifier", "scoped_type_identifier" | "class_declaration" | "object_declaration" | "companion_object" | "type_alias" | "import_alias") => false,
        ("type_identifier", "user_type") => children(parent).iter().filter(|c| c.kind() == "type_identifier").count() == 1,
        ("type_identifier", _) => true,
        _ => false,
    }
}

fn collect<'t>(node: Node<'t>, word: &str, text: &str, out: &mut Vec<Node<'t>>) {
    if matches!(node.kind(), "type_identifier" | "identifier") {
        if &text[node.byte_range()] == word {
            out.push(node);
        }
        return;
    }
    for child in children(node) {
        collect(child, word, text, out);
    }
}

/// The name declaring the type parameter `word` that `at` sees, and the
/// nodes it is seen in.
pub(super) fn declaration<'t>(lang: Lang, at: Node<'t>, word: &str, text: &str) -> Option<(Node<'t>, Vec<Node<'t>>)> {
    let mut found = None;
    let is_word = |n: &Node| &text[n.byte_range()] == word;
    scopes(lang, false, at, text, &mut |names, scope| {
        found = names.iter().find(|n| is_word(n)).map(|n| (*n, scope.to_vec()));
        // A class of the name declared nearer hides it.
        found.is_some() || scope.iter().any(|s| matches!(s.kind(), "class_body" | "interface_body" | "statements" | "block") && children(*s).iter().any(|c| class_name(*c).is_some_and(|n| is_word(&n))))
    });
    found
}

/// The name of the class, interface… the node declares.
fn class_name(node: Node) -> Option<Node> {
    let is_class = matches!(node.kind(), "class_declaration" | "interface_declaration" | "enum_declaration" | "record_declaration" | "object_declaration" | "annotation_type_declaration");
    is_class.then(|| children(node).into_iter().find(|c| matches!(c.kind(), "identifier" | "type_identifier"))).flatten()
}

/// What is around `at`, from the inside: the names of the type parameters
/// each declares that `at` sees, and the nodes they are seen in. Until
/// `done` says so.
///
/// Those of a class aren't seen in what is static in it: Kotlin's nested
/// classes that aren't `inner`. Java's name them there all the same, which
/// is an error, so only `strict` leaves them out.
fn scopes<'t>(lang: Lang, strict: bool, at: Node<'t>, text: &str, done: &mut dyn FnMut(&[Node<'t>], &[Node<'t>]) -> bool) {
    let mut from_static = false;
    let mut inner: Option<Node> = None;
    for node in std::iter::successors(Some(at), |n| n.parent()) {
        let is_class = matches!(node.kind(), "class_declaration" | "object_declaration" | "companion_object" | "interface_declaration" | "record_declaration" | "enum_declaration");
        let mut names = Vec::new();
        let mut around = vec![node];
        // Code that isn't finished: a class's parts are left in an error.
        let is_left = node.kind() == "ERROR" || node.parent().is_none();
        if !((is_class || is_left) && from_static) {
            let mut lists: Vec<Node> = children(node).into_iter().filter(|c| c.kind() == "type_parameters").collect();
            if is_left {
                // The last before.
                lists.retain(|l| l.end_byte() <= at.start_byte() || inner.is_some_and(|i| i.id() == l.id()));
                lists = lists.pop().into_iter().collect();
            }
            // `val <T> List<T>.last: T get() = …`: the parser puts the
            // accessors on lines of their own after the property.
            if matches!(node.kind(), "getter" | "setter")
                && let Some(property) = std::iter::successors(node.prev_named_sibling(), |n| n.prev_named_sibling()).find(|n| !matches!(n.kind(), "getter" | "setter" | "comment" | "line_comment" | "multiline_comment"))
                && property.kind() == "property_declaration"
            {
                lists.extend(children(property).into_iter().filter(|c| c.kind() == "type_parameters"));
                around = vec![property];
            }
            names = lists.into_iter().flat_map(children).filter(|p| p.kind() == "type_parameter").filter_map(|p| children(p).into_iter().find(|c| matches!(c.kind(), "type_identifier" | "identifier"))).collect();
        }
        if around[0].kind() == "property_declaration" {
            around.extend(std::iter::successors(around[0].next_named_sibling(), |n| n.next_named_sibling()).take_while(|n| matches!(n.kind(), "getter" | "setter")));
        }
        if done(&names, &around) {
            return;
        }
        let says = |word: &str| children(node).into_iter().find(|c| c.kind() == "modifiers").is_some_and(|m| text[m.byte_range()].split_whitespace().any(|w| w == word));
        if is_class {
            let member = node.parent().is_some_and(|p| p.kind().ends_with("class_body") || matches!(p.kind(), "interface_body" | "enum_body_declarations" | "ERROR"));
            from_static = member && if lang == Lang::Kotlin { !says("inner") } else { strict && (node.kind() != "class_declaration" || says("static")) };
        } else if strict && matches!(node.kind(), "method_declaration" | "field_declaration" | "static_initializer") {
            from_static |= node.kind() == "static_initializer" || says("static");
        }
        inner = Some(node);
    }
}

#[cfg(test)]
mod tests {
    use super::super::locals::resolve;
    use super::*;

    /// The `n`th `word` of `text`: which one declares it, and those that
    /// use it (by number).
    fn at(lang: Lang, text: &str, word: &str, n: usize) -> Option<(usize, Vec<usize>)> {
        let is_word = |i: usize| [text[..i].chars().next_back(), text[i + word.len()..].chars().next()].iter().flatten().all(|c| !c.is_alphanumeric());
        let all: Vec<usize> = text.match_indices(word).map(|(i, _)| i).filter(|i| is_word(*i)).collect();
        let number = |at: usize| all.iter().position(|i| *i == at).unwrap();
        let local = resolve(lang, text, all[n])?;
        assert!(local.type_parameter && local.on_decl == (local.decl == all[n]));
        Some((number(local.decl), local.uses.into_iter().map(number).collect()))
    }

    #[test]
    fn kotlin_classes_and_functions() {
        let text = "open class A<T>(foo: T, list: List<T>) : B<T>() where T : X {\n    val t: T = foo\n    val T.d: Boolean get() = true\n    fun bar(t: T): T = t\n    fun <R : T> ff() { fun T.b() {} }\n    fun <T> own(t: T) = t as T\n    fun last() = a.T\n}\nfun other(t: T) {}\n";
        let all = vec![1, 2, 3, 4, 5, 6, 7, 8, 9, 10];
        assert_eq!(at(Lang::Kotlin, text, "T", 0), Some((0, all.clone())));
        assert_eq!(at(Lang::Kotlin, text, "T", 9), Some((0, all)));
        assert_eq!(at(Lang::Kotlin, text, "T", 11), Some((11, vec![12, 13])));
        assert_eq!(at(Lang::Kotlin, text, "T", 14), None);
        assert_eq!(at(Lang::Kotlin, text, "T", 15), None);
        let text = "inline fun <reified T> f(a: Any): T {\n    if (a is T) {}\n    return T::class.java.new()\n}\n";
        assert_eq!(at(Lang::Kotlin, text, "T", 3), Some((0, vec![1, 2, 3])));
    }

    #[test]
    fn kotlin_property_accessors_and_aliases() {
        let text = "val <T> List<T>.end: T\n    get() = this[0] as T\nvar <T> A<T>.b: T\n    get() = c as T\n    set(v) { c = v as T }\ntypealias M<T> = Map<T, T>\n";
        assert_eq!(at(Lang::Kotlin, text, "T", 3), Some((0, vec![1, 2, 3])));
        assert_eq!(at(Lang::Kotlin, text, "T", 4), Some((4, vec![5, 6, 7, 8])));
        assert_eq!(at(Lang::Kotlin, text, "T", 10), Some((9, vec![10, 11])));
    }

    #[test]
    fn kotlin_nested_classes_dont_see_the_outer_ones() {
        let text = "class A<T> {\n    class B { val a: T }\n    inner class C { val a: T }\n    companion object { fun <T> of(t: T): A<T> }\n    fun f() { val o = object : X<T> {} }\n}\n";
        assert_eq!(at(Lang::Kotlin, text, "T", 1), None);
        assert_eq!(at(Lang::Kotlin, text, "T", 0), Some((0, vec![2, 6])));
        assert_eq!(at(Lang::Kotlin, text, "T", 5), Some((3, vec![4, 5])));
        // Nor where a class of the name is nearer.
        assert_eq!(at(Lang::Kotlin, "class A<T> {\n    class T\n    val a: T\n}\n", "T", 2), None);
    }

    #[test]
    fn java() {
        let text = "class A<T extends B & C<T>> extends D<T> implements E<T> {\n    <R> A(R r, T t) {}\n    static <T extends X> T f(List<? extends T> x) throws T { T[] a = (T[]) x; this.<T>g(); return h(T::new); }\n    T t = a.T.b;\n    record P<T>(T t) {}\n}\ninterface I<T> { T z(); T.Entry e(); }\n";
        assert_eq!(at(Lang::Java, text, "T", 0), Some((0, vec![1, 2, 3, 4, 13])));
        assert_eq!(at(Lang::Java, text, "T", 12), Some((5, vec![6, 7, 8, 9, 10, 11, 12])));
        assert_eq!(at(Lang::Java, text, "T", 16), Some((15, vec![16])));
        assert_eq!(at(Lang::Java, text, "T", 18), Some((17, vec![18])));
        assert_eq!(at(Lang::Java, text, "T", 19), None);
        assert_eq!(at(Lang::Java, text, "R", 1), Some((0, vec![1])));
    }

    #[test]
    fn seen_where_code_is_typed() {
        let on = |lang, marked: &str| {
            let text = marked.replace('|', "");
            visible(lang, &symbols::parse(lang, &text).unwrap(), &text, marked.find('|').unwrap()).join(" ")
        };
        assert_eq!(on(Lang::Kotlin, "class Box<Item, Key> {\n    fun <Result> f(a: |): Result {}\n}\n"), "Result Item Key");
        assert_eq!(on(Lang::Kotlin, "class Box<Item> {\n    val a: It|\n}\n"), "Item");
        assert_eq!(on(Lang::Kotlin, "class Box<Item> {\n    val a: |\n}\n"), "Item");
        assert_eq!(on(Lang::Kotlin, "class Box<Item> {\n    companion object { val a: | }\n}\n"), "");
        assert_eq!(on(Lang::Kotlin, "class Box<Item|> {\n}\n"), "");
        assert_eq!(on(Lang::Kotlin, "fun <Item> f(): |"), "Item");
        assert_eq!(on(Lang::Kotlin, "fun <Item> f() {}\nfun g(a: |) {}\n"), "");
        assert_eq!(on(Lang::Kotlin, "fun <Item> f() {}\n\n|"), "");
        assert_eq!(on(Lang::Kotlin, "class A {\n    fun <Item> f(a: |)\n\n    fun g() {}\n}\n"), "Item");
        assert_eq!(on(Lang::Java, "class Box<Item> {\n    private It|\n}\n"), "Item");
        assert_eq!(on(Lang::Java, "class Box<Item> {\n    <Result> void f() { Li| }\n}\n"), "Result Item");
        assert_eq!(on(Lang::Java, "class Box<Item> {\n    static <Result> void f() { Li| }\n}\n"), "Result");
        assert_eq!(on(Lang::Java, "class Box<Item> {\n    static class In<Key> { Li| }\n}\n"), "Key");
    }

    #[test]
    fn quick_documentation() {
        let doc = |lang, text: &str| shown(lang, text, text.find("T").unwrap());
        assert_eq!(doc(Lang::Kotlin, "interface Base\n\nclass Some<T: Base>"), Some(("T : Base".into(), 2)));
        assert_eq!(doc(Lang::Kotlin, "inline fun <reified T> f() where T : A<Int>, T : B {}"), Some(("reified T : A<Int>, B".into(), 0)));
        assert_eq!(doc(Lang::Java, "class A<T extends B<T> & C> {}"), Some(("<T> extends B<T> & C".into(), 0)));
    }
}
