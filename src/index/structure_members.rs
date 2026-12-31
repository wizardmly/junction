//! A file's declarations as the Structure view and File Structure nest them.
//!
//! The index keeps a member's container as its enclosing classes, so what a
//! function's body declares and the members of anonymous classes read as
//! members of the class around them. IntelliJ shows them differently:
//! Kotlin's `getStructureViewChildren` puts a body's local classes, local
//! functions and `object : …` literals under the function or property, and
//! Java's `PsiMethodTreeElement` shows a method's local classes but nothing
//! of its anonymous ones.

use super::anonymous::Anonymous;
use super::lang::Lang;
use super::nav::{symbol_target, SymbolMatch};
use super::symbols::{Symbol, SymbolKind};

pub struct Member {
    pub m: SymbolMatch,
    /// Its parent's position in the list, which is before it.
    pub parent: Option<usize>,
    /// The last line of its declaration.
    pub end: u32,
    /// Declared in a function's or property's body: it has no visibility.
    pub local: bool,
}

struct Item {
    symbol: Symbol,
    /// Its position in the file's symbols; `None` for an `object : …`
    /// literal or a nameless companion, which aren't symbols.
    index: Option<usize>,
    /// The object literal or companion that declares it.
    owner: Option<usize>,
    hidden: bool,
}

/// `symbols` and `anonymous` as the index has them for `text`, in the order
/// of the file, each after its parent.
pub fn members(path: &str, lang: Lang, symbols: &[Symbol], anonymous: &[Anonymous], text: &str) -> Vec<Member> {
    let kotlin = lang == Lang::Kotlin;
    let jvm = kotlin || lang == Lang::Java;
    let mut items: Vec<Item> = symbols.iter().enumerate().map(|(i, s)| Item { symbol: s.clone(), index: Some(i), owner: None, hidden: false }).collect();
    // (object literal or companion, its members' positions in the symbols)
    let mut owned: Vec<((u32, u32), Vec<usize>)> = Vec::new();
    if lang == Lang::Java {
        for a in anonymous {
            for &i in &a.members {
                if let Some(item) = items.get_mut(i as usize) {
                    item.hidden = true;
                }
            }
        }
    }
    if kotlin {
        let lines: Vec<&str> = text.lines().collect();
        for a in anonymous {
            let at = (a.class.line, a.class.col);
            let of: Vec<usize> = a.members.iter().map(|&i| i as usize).collect();
            if a.class.name.starts_with("object in ") {
                items.push(synthetic(literal_label(&lines, a.class.line, a.class.col), at, a.class.end_line, a.class.container.clone()));
                owned.push((at, of));
            } else if symbols.iter().any(|s| (s.line, s.col) == at) {
                // An enum entry's body.
                owned.push((at, of));
            }
        }
        for (at, end) in nameless_companions(text) {
            let inside = |s: &Symbol| (s.line, s.col) > at && s.line <= end;
            // The class around it: the innermost one whose lines hold it.
            let class = symbols.iter().filter(|s| s.kind.is_type() && (s.line, s.col) < at && end <= s.end_line).max_by_key(|s| (s.line, s.col));
            let path = class.map(|c| c.container.as_ref().map_or_else(|| c.name.clone(), |o| format!("{o}.{}", c.name)));
            items.push(synthetic("companion object".to_owned(), at, end, path.clone()));
            owned.push((at, symbols.iter().enumerate().filter(|(_, s)| s.container == path && inside(s)).map(|(i, _)| i).collect()));
        }
    }
    items.sort_by_key(|i| (i.symbol.line, i.symbol.col));
    for (at, of) in &owned {
        let Some(owner) = items.iter().position(|i| (i.symbol.line, i.symbol.col) == *at) else { continue };
        for item in &mut items {
            if item.index.is_some_and(|i| of.contains(&i)) {
                item.owner = Some(owner);
            }
        }
    }

    let full = |s: &Symbol| s.container.as_ref().map_or_else(|| s.name.clone(), |c| format!("{c}.{}", s.name));
    let body = |k: SymbolKind| k.is_callable() || matches!(k, SymbolKind::Property | SymbolKind::Field | SymbolKind::Constant | SymbolKind::Variable);
    let mut paths: Vec<Option<String>> = Vec::with_capacity(items.len());
    let mut parents: Vec<Option<usize>> = Vec::with_capacity(items.len());
    for i in 0..items.len() {
        let s = &items[i].symbol;
        let container = s.container.as_ref().and_then(|c| paths.iter().rposition(|p| p.as_ref() == Some(c)));
        // The body it is written in. An object literal may start on the line
        // of the property it initializes.
        let enclosing = jvm.then(|| {
            (0..i).rev().find(|&j| {
                let p = &items[j].symbol;
                body(p.kind) && s.line <= p.end_line && (p.line < s.line || items[i].index.is_none() && p.col < s.col)
            })
        });
        // All three hold it: the one that starts last is the innermost.
        let parent = [container, items[i].owner, enclosing.flatten()].into_iter().flatten().filter(|&p| p < i).max();
        parents.push(parent);
        paths.push(items[i].index.map(|_| full(s)));
    }

    let mut out: Vec<Member> = Vec::with_capacity(items.len());
    // Each item's position in `out`; a hidden one hides what it holds.
    let mut shown: Vec<Option<usize>> = Vec::with_capacity(items.len());
    for (item, parent) in items.into_iter().zip(parents) {
        if item.hidden || parent.is_some_and(|p| shown[p].is_none()) {
            shown.push(None);
            continue;
        }
        let parent = parent.and_then(|p| shown[p]);
        let local = jvm && parent.is_some_and(|p| body(out[p].m.kind) || out[p].local && !out[p].m.kind.is_type());
        let s = item.symbol;
        let m = SymbolMatch { target: symbol_target(path, lang, &s), kind: s.kind, detail: s.detail, score: 0, deprecated: s.deprecated };
        shown.push(Some(out.len()));
        out.push(Member { m, parent, end: s.end_line, local });
    }
    out
}

fn synthetic(name: String, (line, col): (u32, u32), end_line: u32, container: Option<String>) -> Item {
    let symbol = Symbol { name, kind: SymbolKind::Class, line, col, end_line, container, decl: false, detail: Some("object".to_owned()), supers: Vec::new(), deprecated: false };
    Item { symbol, index: None, owner: None, hidden: false }
}

/// `object : A, B()` as written, from the `object` keyword to the body.
fn literal_label(lines: &[&str], line: u32, col: u32) -> String {
    let first = lines.get(line as usize).copied().unwrap_or_default();
    let mut at = first.len();
    let mut units = 0;
    for (byte, c) in first.char_indices() {
        if units >= col {
            at = byte;
            break;
        }
        units += c.len_utf16() as u32;
    }
    let mut written = String::new();
    for part in std::iter::once(&first[at..]).chain(lines.iter().skip(line as usize + 1).take(4).copied()) {
        written.push_str(part.split('{').next().unwrap_or_default());
        written.push(' ');
        if part.contains('{') {
            break;
        }
    }
    let written = written.split_whitespace().collect::<Vec<_>>().join(" ");
    // A supertype list ends at its line when there is no body.
    if written.starts_with("object") { written } else { "object".to_owned() }
}

/// Where each `companion object` without a name starts, and its last line.
fn nameless_companions(text: &str) -> Vec<((u32, u32), u32)> {
    let mut out = Vec::new();
    if !text.contains("companion") {
        return out;
    }
    let Some(tree) = super::symbols::parse(Lang::Kotlin, text) else { return out };
    let lines: Vec<&str> = text.split('\n').collect();
    let mut stack = vec![tree.root_node()];
    while let Some(node) = stack.pop() {
        let mut cursor = node.walk();
        let children: Vec<_> = node.named_children(&mut cursor).collect();
        if node.kind() == "companion_object" && !children.iter().any(|c| c.kind() == "type_identifier") {
            let at = node.start_position();
            let col = lines.get(at.row).and_then(|l| l.get(..at.column)).map_or(0, |before| before.encode_utf16().count());
            out.push(((at.row as u32, col as u32), node.end_position().row as u32));
        }
        stack.extend(children);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each member as `depth name`, depth as dots.
    fn tree(lang: Lang, text: &str) -> Vec<String> {
        let declared = super::super::symbols::declared(lang, text);
        let found = members("a", lang, &declared.symbols, &declared.anonymous, text);
        let mut depths: Vec<usize> = Vec::new();
        found
            .iter()
            .map(|f| {
                let depth = f.parent.map_or(0, |p| depths[p] + 1);
                depths.push(depth);
                format!("{}{}", ".".repeat(depth), f.m.target.name)
            })
            .collect()
    }

    #[test]
    fn a_kotlin_body_holds_its_locals_and_object_literals() {
        let src = "fun screen() {\n    val target = object : DragAndDropTarget {\n        override fun onDrop(e: Event): Boolean {\n            fun read() {}\n            return true\n        }\n        override fun onEnded(e: Event) {}\n    }\n    fun helper() {}\n}\nfun after() {}\n";
        assert_eq!(tree(Lang::Kotlin, src), ["screen", ".object : DragAndDropTarget", "..onDrop", "...read", "..onEnded", ".helper", "after"]);
    }

    #[test]
    fn a_property_holds_the_literal_it_is_initialized_with() {
        let src = "class A {\n    val order = object : Comparator<Int> { override fun compare(a: Int, b: Int) = 0 }\n    fun f() {}\n}\n";
        assert_eq!(tree(Lang::Kotlin, src), ["A", ".order", "..object : Comparator<Int>", "...compare", ".f"]);
    }

    #[test]
    fn a_nameless_companion_holds_its_members() {
        let src = "class A {\n    fun f() {}\n    private companion object {\n        const val TAG = \"a\"\n        fun create() = A()\n    }\n    fun g() {}\n}\n";
        assert_eq!(tree(Lang::Kotlin, src), ["A", ".f", ".companion object", "..TAG", "..create", ".g"]);
    }

    #[test]
    fn a_java_anonymous_class_is_left_out_and_a_local_one_stays() {
        let src = "class A {\n    void f() {\n        view.setOnClickListener(new OnClickListener() {\n            public void onClick(View v) {}\n        });\n        class Local {\n            void g() {}\n        }\n    }\n    void h() {}\n}\n";
        assert_eq!(tree(Lang::Java, src), ["A", ".f", "..Local", "...g", ".h"]);
    }
}
