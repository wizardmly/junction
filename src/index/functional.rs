//! Functional interfaces as Kotlin code sees them: what a lambda passed for
//! a `View.OnClickListener` or a `fun interface` takes and gives (the
//! compiler's SAM conversion).

use std::rc::Rc;

use super::extensions;
use super::java_interop::is_mapped;
use super::kotlin_signature::{self as signature, parts};
use super::kotlin_types::{substitute, unify};
use super::lang::Lang;
use super::nav::{names_type, of_scope};
use super::nested_types;
use super::store::{FileEntry, ProjectIndex};
use super::symbols::{Symbol, SymbolKind};

/// How far above an interface its method is looked for.
const DEPTH: usize = 8;

/// The one method an interface leaves to be written.
pub struct Method<'a> {
    pub path: &'a str,
    pub entry: &'a FileEntry,
    /// The interface declaring it, and as what the one asked for has it:
    /// `Function<T, T>` for a `UnaryOperator<T>`.
    pub class: &'a Symbol,
    pub ty: String,
    pub symbol: &'a Symbol,
}

impl Method<'_> {
    /// What its function type starts with.
    pub fn suspend(&self) -> &'static str {
        if self.symbol.detail.as_deref().is_some_and(|d| d.split(' ').any(|w| w == "suspend")) { "suspend " } else { "" }
    }
}

/// Where a type is written, which tells classes of the same name apart.
#[derive(Clone, Copy)]
pub enum Place<'t> {
    /// In the indexed file of this path.
    File(&'t str),
    /// In a file of this text.
    Text(&'t str),
}

/// The method a lambda stands for where `from` writes the type
/// `ty`; None when that's no functional interface to Kotlin.
pub fn method<'a>(index: &'a ProjectIndex, from: Place, ty: &str) -> Option<Method<'a>> {
    let ty = without_projections(ty.trim().trim_end_matches(['?', '!']));
    let (path, entry, class) = interface(index, from, class_of(&ty))?;
    // One of Kotlin's own must say so, as the `Iterable` it has for Java's
    // doesn't.
    if entry.lang == Lang::Kotlin && class.detail.as_deref() != Some("fun") || is_mapped(path) {
        return None;
    }
    let mut found: Option<Method> = None;
    let mut written: Vec<&str> = vec!["equals", "hashCode", "toString"];
    let mut types = vec![(path, entry, class, ty)];
    let mut at = 0;
    while let Some((path, entry, class, ty)) = types.get(at).cloned() {
        at += 1;
        let own = class.container.as_ref().map_or_else(|| class.name.clone(), |c| format!("{c}.{}", class.name));
        let methods = || entry.symbols.iter().filter(|s| s.kind.is_callable() && s.kind != SymbolKind::Constructor && s.container.as_deref() == Some(own.as_str()));
        let open: Vec<&Symbol> = methods().filter(|s| s.decl && !written.contains(&s.name.as_str())).collect();
        match (&open[..], &found) {
            ([], _) => {}
            ([one], None) => found = Some(Method { path, entry, class, ty: ty.clone(), symbol: one }),
            _ => return None,
        }
        written.extend(methods().map(|s| s.name.as_str()));
        if at > DEPTH {
            break;
        }
        if class.supers.is_empty() {
            continue;
        }
        for above in extensions::direct_supers(index, &ty).unwrap_or_default() {
            if let Some((path, entry, class)) = interface(index, Place::File(path), class_of(&above))
                && !types.iter().any(|t| std::ptr::eq(t.2, class))
            {
                types.push((path, entry, class, above));
            }
        }
    }
    found
}

/// The function type Kotlin converts a lambda from for the interface `ty`,
/// as inference writes it: `(v: View) -> Unit`. What `ty` leaves open is `?`.
pub(super) fn function(index: &ProjectIndex, from: Place, ty: &str, read: &dyn Fn(&str) -> Option<Rc<str>>) -> Option<String> {
    let method = method(index, from, ty)?;
    let text = read(method.path)?;
    let at = |s: &Symbol| crate::domain::rename::offset_of(&text, s.line, s.col);
    let (signature, class_params) = match method.entry.lang {
        Lang::Java => (super::java_types::in_kotlin(&text, method.symbol)?, super::java_types::class_type_params(&text, method.class)),
        _ => (signature::signature(&text, at(method.symbol)?), signature::class_type_params(&text, at(method.class)?)),
    };
    let own = nested_types::path_of(method.class);
    let signature = signature.placed(&|ty| nested_types::declared_type(index, method.path, Some(&own), ty));
    let params: Vec<String> = signature.params.iter().map(|(name, ty)| if name.is_empty() { ty.clone() } else { format!("{name}: {ty}") }).collect();
    let function = format!("{}({}) -> {}", method.suspend(), params.join(", "), signature.returns.as_deref().unwrap_or("Unit"));
    let mut bound = Default::default();
    unify(&format!("{}<{}>", method.class.name, class_params.join(", ")), &method.ty, &class_params, &mut bound);
    substitute(&function, &class_params, &bound)
}

/// The names in `(v: View!, event: MotionEvent!)`.
pub fn parameter_names(params: &str) -> Vec<Option<String>> {
    signature::parameter_names(&format!("{params} -> Unit"))
}

/// `Consumer<? super T>`, `Consumer<in T>` → `Consumer<T>`.
fn without_projections(ty: &str) -> String {
    let mut out = ty.to_owned();
    for word in ["? super ", "? extends "] {
        out = out.replace(word, "");
    }
    for word in ["in ", "out "] {
        for before in ["<", ", "] {
            out = out.replace(&format!("{before}{word}"), before);
        }
    }
    out
}

/// `android.view.View.OnClickListener` → `View.OnClickListener`.
fn class_of(ty: &str) -> &str {
    let mut class = ty.split('<').next().unwrap_or(ty).trim();
    while let Some((_, rest)) = class.split_once('.').filter(|(package, _)| package.starts_with(|c: char| c.is_ascii_lowercase())) {
        class = rest;
    }
    class
}

/// The interface that `class` is in `from`: the file's own, one it
/// imports, or the only one there is.
fn interface<'a>(index: &'a ProjectIndex, from: Place, class: &str) -> Option<(&'a str, &'a FileEntry, &'a Symbol)> {
    let simple = class.rsplit('.').next().filter(|s| s.starts_with(char::is_uppercase))?;
    let mut found: Vec<(&str, &FileEntry, &Symbol)> = index.symbols_named(simple).filter(|(_, e, s)| matches!(e.lang, Lang::Java | Lang::Kotlin) && s.kind.is_type() && names_type(s, class)).collect();
    if let Place::File(from) = from
        && let Some(own) = found.iter().find(|f| f.0 == from)
    {
        found = vec![*own];
    }
    if found.len() > 1 {
        // By the interfaces alone, before the file is read.
        if !found.iter().any(|f| f.2.kind == SymbolKind::Interface) {
            return None;
        }
        // A nested one is named by its class, or in it.
        if !class.contains('.') && found.iter().any(|f| f.2.container.is_none()) {
            found.retain(|f| f.2.container.is_none());
        }
        let text = match from {
            _ if found.len() < 2 => None,
            Place::File(path) => index.read_text(path).map(std::borrow::Cow::from),
            Place::Text(text) => Some(text.into()),
        };
        if let Some(text) = text {
            of_scope(&text, class.split('.').next().unwrap_or(class), &mut found, |f| f.0);
        }
    }
    let first = *found.first()?;
    // The same class of several source sets.
    let same = found.iter().all(|f| f.2.container == first.2.container);
    (same && first.2.kind == SymbolKind::Interface).then_some(first)
}

/// Whether the type `ty` may be a functional interface, by its name alone:
/// [`method`] tells.
pub(super) fn may_be(ty: &str) -> bool {
    let class = class_of(ty.trim().trim_end_matches(['?', '!']));
    !ty.contains("->") && !ty.ends_with(']') && class.len() > 1 && class.starts_with(char::is_uppercase) && !matches!(parts(class).0, "String" | "CharSequence" | "Integer" | "Object" | "Any" | "Int" | "Long" | "Float" | "Double" | "Boolean" | "Class" | "List" | "Set" | "Map" | "Collection")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::index::nav::tests::project;

    #[test]
    fn a_lambda_stands_for_the_one_method() {
        let view = "package a;\n\npublic class View {\n    public interface OnClickListener {\n        void onClick(View v);\n    }\n    public interface OnTouchListener {\n        boolean onTouch(View v, String event);\n        default void more() {}\n        static void none() {}\n    }\n    public interface Two {\n        void one();\n        void two();\n    }\n}\n";
        let functions = "package f;\n\npublic interface Function<T, R> {\n    R apply(T t);\n    boolean equals(Object o);\n}\n";
        let unary = "package f;\n\npublic interface UnaryOperator<T> extends Function<T, T> {\n    static void identity() {}\n}\n";
        let kotlin = "package k\n\nfun interface Task<T> {\n    fun run(value: T): Int\n}\nfun interface Collector<in T> {\n    suspend fun emit(value: T)\n}\ninterface Plain {\n    fun run()\n}\n";
        let dialog = "package a;\n\npublic interface DialogInterface {\n    interface OnClickListener {\n        void onClick(DialogInterface dialog, int which);\n    }\n}\n";
        let (_dir, index) = project(&[("a/View.java", view), ("a/DialogInterface.java", dialog), ("f/Function.java", functions), ("f/UnaryOperator.java", unary), ("k/Task.kt", kotlin), ("jdk/java/lang/Iterable.java", "package java.lang;\n\npublic interface Iterable<T> {\n    Object iterator();\n}\n")]);
        let of = |from: &str, ty: &str| function(&index, Place::File(from), ty, &|p| index.read_text(p).map(Rc::from)).unwrap_or_default();
        assert_eq!(of("a/View.java", "OnClickListener"), "(v: View) -> Unit");
        assert_eq!(of("a/DialogInterface.java", "OnClickListener"), "(dialog: DialogInterface, which: Int) -> Unit");
        assert_eq!(of("k/Task.kt", "View.OnClickListener?"), "(v: View) -> Unit");
        assert_eq!(of("k/Task.kt", "a.View.OnTouchListener"), "(v: View, event: String) -> Boolean");
        assert_eq!(of("k/Task.kt", "Function<in Topic, out List<K>>"), "(t: Topic) -> List<K>");
        assert_eq!(of("k/Task.kt", "UnaryOperator<Topic>"), "(t: Topic) -> Topic");
        assert_eq!(of("k/Task.kt", "Task<String>"), "(value: String) -> Int");
        assert_eq!(of("k/Task.kt", "Collector<String>"), "suspend (value: String) -> Unit");
        assert_eq!(["Plain", "View", "View.Two", "OnClickListener", "Missing", "Iterable<Int>"].map(|ty| of("k/Task.kt", ty)), [""; 6]);
    }
}
