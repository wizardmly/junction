//! Safe Delete's (Alt+Delete) view of the syntax tree: the declaration
//! whose name is at the caret (a class, function, property or field, or a
//! local), what kind it is, and the lines deleting it removes (with a doc
//! comment right above it).

use super::symbols::NodeAt;
use std::ops::Range;

use tree_sitter::Node;

use super::extract_method::children;
use super::lang::Lang;
use super::symbols;
use crate::domain::line_edit::{declaration_lines, line_end, past_trailing_comment};

/// A declaration to delete.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Declaration {
    pub name: String,
    /// "Function", "Class", "Property", … as IntelliJ's messages name it.
    pub kind: &'static str,
    pub name_offset: usize,
    /// Its lines (and its doc comment's), as deleting it removes them.
    pub lines: Range<usize>,
}

fn named<'t>(node: Node<'t>, kinds: &[&str]) -> Option<Node<'t>> {
    children(node).into_iter().find(|c| kinds.contains(&c.kind()))
}

/// The declaration node a declaration kind names, and its name node.
fn declaration<'t>(lang: Lang, n: Node<'t>) -> Option<(&'static str, Node<'t>)> {
    match (lang, n.kind()) {
        (Lang::Kotlin, "function_declaration") => Some(("Function", named(n, &["simple_identifier"])?)),
        (Lang::Kotlin, "class_declaration") => Some(("Class", named(n, &["type_identifier"])?)),
        (Lang::Kotlin, "object_declaration") => Some(("Object", named(n, &["type_identifier"])?)),
        (Lang::Kotlin, "type_alias") => Some(("Type alias", named(n, &["type_identifier"])?)),
        (Lang::Kotlin, "property_declaration") => Some(("Property", named(named(n, &["variable_declaration"])?, &["simple_identifier"])?)),
        (Lang::Java, "method_declaration") => Some(("Method", n.child_by_field_name("name")?)),
        (Lang::Java, "class_declaration" | "interface_declaration" | "enum_declaration" | "record_declaration") => Some(("Class", n.child_by_field_name("name")?)),
        // One declarator per declaration only: `int a, b;` would lose both.
        (Lang::Java, "field_declaration" | "local_variable_declaration") => {
            let declarators: Vec<Node> = children(n).into_iter().filter(|c| c.kind() == "variable_declarator").collect();
            let kind = if n.kind() == "field_declaration" { "Field" } else { "Variable" };
            (declarators.len() == 1).then(|| declarators[0].child_by_field_name("name")).flatten().map(|name| (kind, name))
        }
        _ => None,
    }
}

/// What deleting the declaration at `range` removes: its lines, or only
/// itself when other code shares them.
fn removed(text: &str, range: Range<usize>) -> Range<usize> {
    let before = text[..range.start].rsplit('\n').next().unwrap_or_default();
    let semicolons = text[range.end..].len() - text[range.end..].trim_start_matches([';', ' ', '\t']).len();
    let after = past_trailing_comment(text, range.end + semicolons);
    let last = text[after..line_end(text, after)].trim().is_empty();
    if before.trim().is_empty() && last {
        declaration_lines(text, range)
    } else if last {
        range.start - (before.len() - before.trim_end().len())..range.end
    } else {
        range.start..range.end + semicolons
    }
}

/// The declaration whose name is at `offset`.
pub fn declaration_at(lang: Lang, text: &str, offset: usize) -> Option<Declaration> {
    if !matches!(lang, Lang::Kotlin | Lang::Java) {
        return None;
    }
    let tree = symbols::parse(lang, text)?;
    let mut node = tree.root_node().node_at(offset, offset);
    while let Some(n) = node {
        if let Some((kind, name)) = declaration(lang, n) {
            if !(name.start_byte() <= offset && offset <= name.end_byte()) {
                return None;
            }
            // The comments right above go with it.
            let start = symbols::comments_above_start(n, text);
            let kind = if kind == "Property" && n.parent().is_some_and(|p| p.kind() == "statements") { "Variable" } else { kind };
            return Some(Declaration { name: text[name.byte_range()].to_owned(), kind, name_offset: name.start_byte(), lines: removed(text, start..n.end_byte()) });
        }
        node = n.parent();
    }
    None
}

/// Whether `text` holds nothing but its package, imports, file
/// annotations and comments: what's left of a file after deleting its only
/// class, which IntelliJ's Safe Delete deletes with it.
pub fn only_header(text: &str) -> bool {
    // Block comments out first, then line by line.
    let mut rest = text;
    let mut code = String::new();
    while let Some(start) = rest.find("/*") {
        code.push_str(&rest[..start]);
        let Some(end) = rest[start..].find("*/") else { return code.lines().map(str::trim).all(header_line) };
        rest = &rest[start + end + 2..];
    }
    code.push_str(rest);
    code.lines().map(str::trim).all(header_line)
}

fn header_line(line: &str) -> bool {
    line.is_empty() || line.starts_with("//") || line.starts_with("package ") || line.starts_with("import ") || line.starts_with("@file:")
}

/// A use Safe Delete takes with the declaration instead of refusing, as
/// IntelliJ's safe usages: an import of it, or a plain assignment to a
/// Java field whose value is safe to drop (JavaSafeDeleteProcessor's
/// `isInNonStaticImport` and `SafeDeleteFieldWriteReference`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SafeUse {
    Import,
    Assignment,
}

/// What the use on `line` is, when it goes with a `kind` named `name`.
pub fn safe_use(kind: &str, name: &str, line: &str) -> Option<SafeUse> {
    let line = line.trim();
    if let Some(rest) = line.strip_prefix("import ") {
        let rest = rest.trim_start();
        let path = rest.strip_prefix("static ").unwrap_or(rest).trim_end().trim_end_matches(';').trim_end();
        // A qualified name ending in this one (an alias would leave its uses behind).
        let segments: Vec<&str> = path.split('.').collect();
        let plain = segments.len() > 1 && segments.iter().all(|s| identifier(s));
        return (plain && segments.last() == Some(&name)).then_some(SafeUse::Import);
    }
    if kind != "Field" {
        return None;
    }
    let statement = line.strip_suffix(';')?;
    let (left, right) = statement.split_once('=')?;
    let left = left.trim();
    let target = left.strip_prefix("this.").unwrap_or(left).trim();
    (target == name && !right.starts_with('=') && safe_copy(right.trim())).then_some(SafeUse::Assignment)
}

fn identifier(s: &str) -> bool {
    let s = s.trim_matches('`');
    s.chars().next().is_some_and(|c| c.is_alphabetic() || c == '_') && s.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '$')
}

/// A value dropping which loses nothing, as IntelliJ's
/// `RefactoringUtil.verifySafeCopyExpression`: a literal, `this`, or a
/// (qualified) variable.
fn safe_copy(value: &str) -> bool {
    let number = value.chars().next().is_some_and(|c| c.is_ascii_digit() || c == '-') && value.chars().skip(1).all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_');
    let string = value.len() >= 2 && value.starts_with('"') && value.ends_with('"') && !value[1..value.len() - 1].contains('"');
    let char = value.len() >= 3 && value.starts_with('\'') && value.ends_with('\'') && value.len() <= 8;
    number || string || char || (!value.is_empty() && value.split('.').all(identifier))
}

/// A constructor's parameter that only set the deleted field: once the
/// `assignments` (lines of `old`) go with `removed` (all the lines that
/// go), the parameter the first one assigned from is unused in `new`, so
/// IntelliJ offers to delete it too (JavaSafeDeleteProcessor's
/// `createParameterCallHierarchyUsageInfo`). Its constructor in `new`,
/// and its index.
pub fn freed_parameter(lang: Lang, old: &str, new: &str, assignments: &[Range<usize>], removed: &[Range<usize>]) -> Option<(crate::domain::change_signature::Signature, usize)> {
    use super::change_signature::signature_at;
    assignments.iter().find_map(|line| {
        let value = old[line.clone()].trim().strip_suffix(';')?.split_once('=')?.1.trim();
        if !identifier(value) {
            return None;
        }
        let before: usize = removed.iter().filter(|r| r.end <= line.start).map(|r| r.len()).sum();
        let signature = signature_at(lang, new, (line.start - before).min(new.len())).ok()?;
        let ix = signature.params.iter().position(|p| p.name == value)?;
        (signature.constructor && signature.params[ix].uses.is_empty() && !signature.params[ix].property).then_some((signature, ix))
    })
}

/// The byte range of 0-based line `line` in `text`, with its line break.
pub fn line_range(text: &str, line: u32) -> Option<Range<usize>> {
    let mut start = 0;
    for _ in 0..line {
        start += text[start..].find('\n')? + 1;
    }
    (start < text.len()).then(|| start..text[start..].find('\n').map_or(text.len(), |e| start + e + 1))
}

/// `text` without `ranges` (each a run of whole lines; overlaps merge).
pub fn without(text: &str, mut ranges: Vec<Range<usize>>) -> String {
    ranges.sort_by_key(|r| r.start);
    let (mut out, mut at) = (String::with_capacity(text.len()), 0);
    for r in ranges {
        if r.start > at {
            out.push_str(&text[at..r.start]);
        }
        at = at.max(r.end);
    }
    out.push_str(&text[at.min(text.len())..]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_declarations_to_delete() {
        let text = "class Cart {\n    /** The total. */\n    fun total() = 1\n\n    val rate = 2\n}\n";
        let d = declaration_at(Lang::Kotlin, text, text.find("total()").unwrap()).unwrap();
        assert_eq!((d.name.as_str(), d.kind), ("total", "Function"));
        assert_eq!(&text[d.lines.clone()], "    /** The total. */\n    fun total() = 1\n\n");
        let d = declaration_at(Lang::Kotlin, text, text.find("rate").unwrap()).unwrap();
        assert_eq!((d.kind, &text[d.lines]), ("Property", "\n    val rate = 2\n"));
        // Not on a name: nothing.
        assert!(declaration_at(Lang::Kotlin, text, text.find("= 1").unwrap()).is_none());
        let java = "class A {\n  int x;\n  void f() { }\n}\n";
        assert_eq!(declaration_at(Lang::Java, java, java.find("x;").unwrap()).unwrap().kind, "Field");
        assert_eq!(declaration_at(Lang::Java, java, java.find("A").unwrap()).unwrap().kind, "Class");
    }

    #[test]
    fn the_line_above_is_not_taken_with_its_comment() {
        let removed = |lang, text: &str, name: &str| {
            let d = declaration_at(lang, text, text.find(name).unwrap()).unwrap();
            text[d.lines].to_owned()
        };
        let java = "class P {\n    private int a; // two\n    private int b;\n    int c; /* c */\n    // about d\n    // and more\n    int d;\n}\n";
        assert_eq!(removed(Lang::Java, java, "b;"), "    private int b;\n");
        assert_eq!(removed(Lang::Java, java, "d;"), "    // about d\n    // and more\n    int d;\n");
        let kt = "class P {\n    val a = 1 // two\n    val b = 2\n    fun f() {} // f\n    fun g() {}\n}\n";
        assert_eq!(removed(Lang::Kotlin, kt, "b ="), "    val b = 2\n");
        assert_eq!(removed(Lang::Kotlin, kt, "g()"), "    fun g() {}\n");
        // Sharing its line with other code: only itself.
        let java = "class P {\n    int x; int y;\n}\n";
        assert_eq!(removed(Lang::Java, java, "x;"), "int x; ");
        assert_eq!(removed(Lang::Java, java, "y;"), " int y;");
        assert_eq!(removed(Lang::Kotlin, "class P { val a = 1 }\n", "a ="), "val a = 1 ");
    }

    #[test]
    fn a_file_left_with_its_header_only() {
        assert!(only_header("package a\n\nimport b.C\n/* x\n * y */\n@file:JvmName(\"A\")\n// z\n"));
        assert!(only_header("package a;\n\nimport java.util.List;\n\n"));
        assert!(!only_header("package a\n\nfun other() {}\n"));
        assert!(!only_header("package a\n/* c */ val x = 1\n"));
    }

    #[test]
    fn imports_and_plain_field_writes_go_with_it() {
        assert_eq!(safe_use("Class", "Cart", "import shop.Cart"), Some(SafeUse::Import));
        assert_eq!(safe_use("Class", "Cart", "import shop.Cart;"), Some(SafeUse::Import));
        assert_eq!(safe_use("Method", "total", "import static shop.Cart.total;"), Some(SafeUse::Import));
        assert_eq!(safe_use("Function", "total", "import shop.total"), Some(SafeUse::Import));
        // An alias, a wildcard or another name stays a use.
        assert_eq!(safe_use("Class", "Cart", "import shop.Cart as Basket"), None);
        assert_eq!(safe_use("Class", "Cart", "import shop.Cart.*"), None);
        assert_eq!(safe_use("Class", "Cart", "import shop.CartView"), None);
        assert_eq!(safe_use("Field", "count", "this.count = count;"), Some(SafeUse::Assignment));
        assert_eq!(safe_use("Field", "count", "count = 0;"), Some(SafeUse::Assignment));
        assert_eq!(safe_use("Field", "name", "name = \"a\";"), Some(SafeUse::Assignment));
        // A value with side effects, a read, a comparison, or not a field: kept.
        assert_eq!(safe_use("Field", "count", "count = next();"), None);
        assert_eq!(safe_use("Field", "count", "total = count;"), None);
        assert_eq!(safe_use("Field", "count", "if (count == 0) return;"), None);
        assert_eq!(safe_use("Property", "count", "count = 0"), None);
    }

    #[test]
    fn deletes_whole_lines() {
        let text = "a\nb\nc\nd";
        assert_eq!(line_range(text, 1), Some(2..4));
        assert_eq!(line_range(text, 3), Some(6..7));
        assert_eq!(line_range(text, 4), None);
        assert_eq!(without(text, vec![4..6, 0..2, 2..4]), "d");
    }

    #[test]
    fn a_parameter_that_only_set_the_field() {
        let old = "class C {\n    int n;\n    String s;\n    C(int n, String s) {\n        this.n = n;\n        this.s = s;\n    }\n}\n";
        let decl = line_range(old, 1).unwrap();
        let assignment = line_range(old, 4).unwrap();
        let new = without(old, vec![decl.clone(), assignment.clone()]);
        let (signature, ix) = freed_parameter(Lang::Java, old, &new, &[assignment.clone()], &[decl.clone(), assignment.clone()]).unwrap();
        assert!(signature.constructor);
        assert_eq!(signature.params[ix].name, "n");
        // Still used elsewhere in the constructor: kept.
        let old2 = old.replace("this.s = s;", "this.s = s + n;");
        let new2 = without(&old2, vec![decl.clone(), assignment.clone()]);
        assert!(freed_parameter(Lang::Java, &old2, &new2, &[assignment.clone()], &[decl, assignment]).is_none());
    }
}
