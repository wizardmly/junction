//! Alt+Enter › Create local variable / parameter / property from a Kotlin
//! name nothing resolves, as the Kotlin plugin's `createFromUsage` does:
//! the type from how the value is used, `var` when it is assigned, a member
//! or extension property after a receiver.

use std::ops::Range;

use tree_sitter::Node;

use super::create_function::{self as core, Declared, FromUsage, IntoClass, Receiver, Types};
use super::lang::Lang;
use super::store::ProjectIndex;
use super::{kotlin_types, symbols};
use crate::domain::create_function as cf;
use crate::domain::imports::ImportStyle;

/// The name at the offset, and how it is used.
struct Usage<'t> {
    name: String,
    start: usize,
    /// The expression that is the variable: the name, or `x.name`.
    value: Node<'t>,
    on: Option<Node<'t>>,
    /// The assignment it is the target of.
    assignment: Option<Node<'t>>,
}

/// Names that look unresolved but aren't to be created.
const BUILT_IN: &[&str] = &["it", "field", "this", "super", "null", "true", "false"];

/// Roots of packages written out (`android.os.Build`).
const PACKAGES: &[&str] = &["android", "androidx", "com", "dagger", "io", "java", "javax", "kotlin", "kotlinx", "net", "org"];

fn usage<'t>(root: Node<'t>, text: &str, offset: usize) -> Option<Usage<'t>> {
    let word = |c: char| c.is_alphanumeric() || c == '_';
    let offset = offset.min(text.len());
    let start = text[..offset].char_indices().rev().take_while(|(_, c)| word(*c)).last().map_or(offset, |(i, _)| i);
    let end = offset + text[offset..].chars().take_while(|c| word(*c)).map(char::len_utf8).sum::<usize>();
    let name = &text[start..end];
    if !name.starts_with(|c: char| c.is_lowercase() || c == '_') || name == "_" || BUILT_IN.contains(&name) || cf::is_keyword(name) {
        return None;
    }
    let node = root.descendant_for_byte_range(start, end).filter(|n| matches!(n.kind(), "simple_identifier" | "interpolated_identifier") && n.byte_range() == (start..end))?;
    let parent = node.parent()?;
    // `a using b`: the middle of an infix expression is a function.
    if parent.kind() == "infix_expression" && parent.child(0) != Some(node) && parent.child(2) != Some(node) {
        return None;
    }
    let mut usage = Usage { name: name.to_owned(), start, value: node, on: None, assignment: None };
    let target = |assigned: Node<'t>| assigned.parent().filter(|a| a.kind() == "assignment" && a.child(1).is_some_and(|op| op.kind() == "="));
    match parent.kind() {
        // A call is Create function's.
        "call_expression" if parent.child(0) == Some(node) => return None,
        "navigation_suffix" => {
            let outer = parent.parent()?;
            if outer.kind() == "navigation_expression" {
                if outer.parent().is_some_and(|c| c.kind() == "call_expression" && c.child(0) == Some(outer)) || text[..start].trim_end().ends_with("::") {
                    return None;
                }
                usage.value = outer;
                usage.on = outer.child(0);
            } else if outer.kind() == "directly_assignable_expression" {
                usage.value = outer;
                usage.on = outer.child(0);
                usage.assignment = target(outer);
                usage.assignment?;
            } else {
                return None;
            }
        }
        "directly_assignable_expression" if parent.child_count() == 1 => {
            usage.value = parent;
            usage.assignment = target(parent);
            usage.assignment?;
        }
        "value_argument" if node.next_sibling().is_some_and(|s| s.kind() == "=") => return None,
        // Declarations, imports, labels, `::name`.
        "variable_declaration" | "parameter" | "function_declaration" | "class_parameter" | "identifier" | "import_alias" | "lambda_parameters" | "enum_entry" | "label" | "callable_reference" | "user_type" | "catch_block" => return None,
        _ => {}
    }
    if text[..start].trim_end().ends_with("::") {
        return None;
    }
    Some(usage)
}

/// The statement of a block that holds `node`, and the block's statements.
fn statement_of(node: Node) -> Option<(Node, Node)> {
    let mut at = node;
    while let Some(parent) = at.parent() {
        match parent.kind() {
            "statements" => return Some((at, parent)),
            "class_body" | "enum_class_body" | "source_file" => return None,
            _ => at = parent,
        }
    }
    None
}

/// Whether `name` is assigned (`name = …`, `name += …`, `name++`)
/// within `range`.
fn assigned(text: &str, range: Range<usize>, name: &str) -> bool {
    let word = |c: char| c.is_alphanumeric() || c == '_';
    text[range.clone()].match_indices(name).any(|(i, _)| {
        let at = range.start + i;
        if text[..at].ends_with(word) || text[..at].ends_with('.') {
            return false;
        }
        let after = text[at + name.len()..].trim_start_matches([' ', '\t']);
        after.starts_with('=') && !after.starts_with("==") || ["+=", "-=", "*=", "/=", "%=", "++", "--"].iter().any(|op| after.starts_with(op))
    })
}

/// The value a new `val` starts with, when the type has an obvious one.
fn default_value(ty: &str) -> Option<&'static str> {
    Some(match ty {
        "Int" | "Short" | "Byte" => "0",
        "Long" => "0L",
        "Double" => "0.0",
        "Float" => "0.0f",
        "Boolean" => "false",
        "String" => "\"\"",
        "Char" => "' '",
        "Unit" => "Unit",
        "Any" => "null",
        t if t.ends_with('?') => "null",
        _ => return None,
    })
}

/// The items for the name at `offset` of the Kotlin file at `path`.
pub fn candidates(index: &ProjectIndex, path: &str, text: &str, offset: usize) -> Vec<FromUsage> {
    found(index, path, text, offset).unwrap_or_default()
}

fn found(index: &ProjectIndex, path: &str, text: &str, offset: usize) -> Option<Vec<FromUsage>> {
    // Cheap: most carets aren't on a lower-case name.
    let after = text[offset.min(text.len())..].chars().next();
    let before = text[..offset.min(text.len())].chars().next_back();
    if !after.into_iter().chain(before).any(|c| c.is_alphanumeric() || c == '_') {
        return None;
    }
    let tree = symbols::parse(Lang::Kotlin, text)?;
    let usage = usage(tree.root_node(), text, offset)?;
    let name = usage.name.as_str();
    let receiver = match usage.on {
        Some(on) => Some(core::receiver(index, text, usage.start, on)?),
        None => {
            if PACKAGES.contains(&name) && text[usage.start + name.len()..].starts_with('.') {
                return None;
            }
            None
        }
    };
    let own_class = matches!(receiver, Some(Receiver::This));
    let (receiver, by_name) = match receiver {
        None | Some(Receiver::This) => {
            if core::resolves(index, path, text, name, usage.start, usage.value) {
                return None;
            }
            (None, false)
        }
        // The name may be inherited from a class that isn't known.
        Some(Receiver::Class(ty)) if core::receivers_known(index, text, usage.start) => (Some(ty), true),
        Some(Receiver::Class(_)) => return None,
        Some(Receiver::Value(ty)) => (Some(ty), false),
    };
    if let Some(ty) = &receiver
        && core::member_taken(index, path, text, name, ty, by_name)
    {
        return None;
    }

    // The type, from what is assigned or what the use expects.
    let mut types = Types { index, text, imports: Vec::new() };
    let ty = match usage.assignment {
        Some(assignment) => types.of(assignment.named_child(assignment.named_child_count().checked_sub(1)? as u32)?.byte_range()),
        None if usage.value.kind() == "interpolated_identifier" => "String".to_owned(),
        None => types.expected(usage.value).unwrap_or_else(|| "Any".to_owned()),
    };
    let ty = if ty == "Any?" { "Any".to_owned() } else { ty };
    let mut needed = types.imports;
    needed.sort();
    needed.dedup();

    let mut out = Vec::new();
    match &receiver {
        None if own_class => {
            let class = core::class_around(usage.value)?;
            let class = &text[class.byte_range()];
            let line = text[..core::class_around(usage.value)?.start_byte()].matches('\n').count() as u32;
            let keyword = if usage.assignment.is_some() { "var" } else { "val" };
            out.extend(member(path, text, class, line, false, format!("private {keyword} {name}: {ty}"), &ty, format!("Create member property '{class}.{name}'"), needed));
        }
        None => {
            out.extend(local(path, text, &usage, &ty, &needed));
            out.extend(parameter(path, text, &usage, &ty, &needed));
            out.extend(constructor_property(path, text, &usage, &ty, &needed));
            out.extend(property(path, text, &usage, &ty, needed));
        }
        Some(receiver_type) => {
            let class = kotlin_types::class_name(receiver_type);
            let class = class.rsplit('.').next()?;
            let keyword = if usage.assignment.is_some() { "var" } else { "val" };
            let declared = core::project_class(index, text, class);
            if let Some((file, line, object)) = declared {
                let same = file == path;
                let source = if same { Some(text.to_owned()) } else { core::read(index, file) };
                if let Some(source) = source {
                    let companion = by_name && !object;
                    // A value assigned from outside is usually set later.
                    let late = keyword == "var" && !ty.ends_with('?') && !matches!(ty.as_str(), "Int" | "Long" | "Short" | "Byte" | "Boolean" | "Double" | "Float" | "Char");
                    let declaration = format!("{}{keyword} {name}: {ty}", if late { "lateinit " } else { "" });
                    let title = format!("Create member property '{class}{}.{name}'", if companion { ".Companion" } else { "" });
                    let imports = if same { needed.clone() } else { core::imports_for(index, text, &source, std::iter::once(&ty)) };
                    let found = member(file, &source, class, line, companion, declaration, &ty, title, imports);
                    out.extend(found.map(|c| if same { FromUsage { into: None, ..c } } else { c }));
                }
            }
            if !by_name {
                let mut imports = needed;
                imports.extend(kotlin_types::imports(index, ImportStyle::Kotlin, text, receiver_type));
                out.extend(extension(path, text, &usage, receiver_type, class, &ty, imports));
            }
        }
    }
    Some(out)
}

/// A property written into the class `class` of `source`.
#[allow(clippy::too_many_arguments)]
fn member(file: &str, source: &str, class: &str, line: u32, companion: bool, declaration: String, ty: &str, title: String, imports: Vec<String>) -> Option<FromUsage> {
    let into = IntoClass { class: class.to_owned(), line, companion, declared: Declared::Property(declaration, ty.to_owned()) };
    let (range, replacement) = core::into_class(source, &into)?;
    core::item(title, file, range, replacement, ty, imports).map(|c| FromUsage { into: Some(into), ..c })
}

/// `val name = …` before the statement, or `var` in front of its first
/// assignment.
fn local(path: &str, text: &str, usage: &Usage, ty: &str, imports: &[String]) -> Option<FromUsage> {
    let (statement, block) = statement_of(usage.value)?;
    let name = &usage.name;
    let title = format!("Create local variable '{name}'");
    let start = statement.start_byte();
    if usage.assignment == Some(statement) {
        return core::item(title, path, start..usage.start + name.len(), format!("var {name}"), name, imports.to_vec());
    }
    let indent = core::line_indent(text, start);
    // `{ name }` on one line has nowhere to put it.
    if text[..start].rsplit('\n').next() != Some(indent) {
        return None;
    }
    let keyword = if assigned(text, block.byte_range(), name) { "var" } else { "val" };
    let (declaration, value) = match default_value(ty) {
        Some(value) => (format!("{keyword} {name} = {value}"), value),
        None => (format!("{keyword} {name}: {ty} = TODO()"), "TODO()"),
    };
    core::item(title, path, start..start, format!("{declaration}\n{indent}"), value, imports.to_vec())
}

/// `, name: T` at the end of the enclosing function's parameters.
fn parameter(path: &str, text: &str, usage: &Usage, ty: &str, imports: &[String]) -> Option<FromUsage> {
    let function = std::iter::successors(Some(usage.value), |n| n.parent()).take_while(|n| !matches!(n.kind(), "class_body" | "enum_class_body")).find(|n| n.kind() == "function_declaration")?;
    let list = core::child(function, "function_value_parameters")?;
    let name = &usage.name;
    let (range, replacement) = appended(text, list, &format!("{name}: {ty}"))?;
    core::item(format!("Create parameter '{name}'"), path, range, replacement, ty, imports.to_vec())
}

/// `parameter` written before the `)` closing `list`, on its own line when
/// the others are.
fn appended(text: &str, list: Node, parameter: &str) -> Option<(Range<usize>, String)> {
    let close = list.end_byte().checked_sub(1).filter(|c| text[*c..].starts_with(')'))?;
    let end = text[..close].trim_end().len();
    let comma = !text[..end].ends_with(['(', ',']);
    let each_on_a_line = text[end..close].contains('\n') && !text[..end].ends_with('(');
    let lead = if each_on_a_line {
        format!("{}\n{}", if comma { "," } else { "" }, core::line_indent(text, end))
    } else if comma {
        ", ".to_owned()
    } else if text[..end].ends_with(',') {
        " ".to_owned()
    } else {
        String::new()
    };
    Some((end..end, format!("{lead}{parameter}")))
}

/// `val name: T` in the primary constructor of the class around.
fn constructor_property(path: &str, text: &str, usage: &Usage, ty: &str, imports: &[String]) -> Option<FromUsage> {
    let mut at = usage.value;
    while !matches!(at.kind(), "class_declaration" | "object_declaration" | "object_literal" | "companion_object" | "enum_entry") {
        at = at.parent()?;
    }
    let body = core::child(at, "class_body");
    let header = &text[at.start_byte()..body.map_or(at.end_byte(), |b| b.start_byte())];
    // Objects and interfaces have no constructor; enum entries would each
    // need the value.
    if at.kind() != "class_declaration" || header.split_whitespace().any(|w| w == "interface" || w == "enum") {
        return None;
    }
    let name = &usage.name;
    let keyword = if usage.assignment.is_some() { "var" } else { "val" };
    let declaration = format!("{keyword} {name}: {ty}");
    let (range, replacement) = match core::child(at, "primary_constructor") {
        // The `(…)` may be the constructor itself or follow its modifiers.
        Some(constructor) => appended(text, constructor, &declaration)?,
        None => {
            let secondary = body.is_some_and(|b| core::child(b, "secondary_constructor").is_some());
            let after = core::child(at, "type_parameters").or_else(|| core::child(at, "type_identifier"))?;
            if secondary {
                return None;
            }
            (after.end_byte()..after.end_byte(), format!("({declaration})"))
        }
    };
    core::item(format!("Create property '{name}' as constructor parameter"), path, range, replacement, ty, imports.to_vec())
}

/// A member property of the class around, else a top-level one above the
/// declaration.
fn property(path: &str, text: &str, usage: &Usage, ty: &str, imports: Vec<String>) -> Option<FromUsage> {
    let name = &usage.name;
    let keyword = if usage.assignment.is_some() { "var" } else { "val" };
    let title = format!("Create property '{name}'");
    if let Some(class) = core::class_around(usage.value) {
        let line = text[..class.start_byte()].matches('\n').count() as u32;
        let found = member(path, text, &text[class.byte_range()], line, false, format!("private {keyword} {name}: {ty}"), ty, title, imports);
        return found.map(|c| FromUsage { into: None, ..c });
    }
    let (declaration, _) = core::enclosing_declaration(usage.value);
    let mut start = declaration.start_byte();
    // Above the declaration's doc comment.
    let mut at = declaration;
    while let Some(comment) = at.prev_sibling().filter(|c| c.kind().ends_with("comment") && text[c.end_byte()..start].matches('\n').count() == 1) {
        start = comment.start_byte();
        at = comment;
    }
    core::item(title, path, start..start, format!("{keyword} {name}: {ty}\n\n"), ty, imports)
}

/// `private val T.name: U` with a getter, after the declaration around.
fn extension(path: &str, text: &str, usage: &Usage, receiver: &str, class: &str, ty: &str, imports: Vec<String>) -> Option<FromUsage> {
    let mut declaration = core::enclosing_declaration(usage.value).0;
    while let Some(parent) = declaration.parent().filter(|p| p.kind() != "source_file") {
        declaration = parent;
    }
    let name = &usage.name;
    let unit = crate::domain::surround::indent_unit(text);
    let receiver = if receiver.contains("->") { format!("({receiver})") } else { receiver.to_owned() };
    let body = cf::BODY;
    let written = match usage.assignment {
        Some(_) => format!("\n\nprivate var {receiver}.{name}: {ty}\n{unit}get() = {body}\n{unit}set(value) {{}}"),
        None => format!("\n\nprivate val {receiver}.{name}: {ty}\n{unit}get() = {body}"),
    };
    let end = declaration.end_byte();
    let rest = text[end..].lines().next().unwrap_or("");
    let at = if rest.trim_start().starts_with("//") { end + rest.len() } else { end };
    core::item(format!("Create extension property '{class}.{name}'"), path, at..at, written, body, imports)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn project(files: &[(&str, &str)]) -> (PathBuf, ProjectIndex) {
        static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!("junction-create-var-{}-{n}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(&dir).unwrap();
        std::process::Command::new("git").args(["init", "-q"]).current_dir(&dir).output().unwrap();
        for (path, text) in files {
            std::fs::write(dir.join(path), text).unwrap();
        }
        let mut index = ProjectIndex::load(&dir);
        index.update(&|_, _| {});
        (dir, index)
    }

    /// The items' titles, and what each makes of the file it writes.
    fn run(files: &[(&str, &str)], main: &str) -> (Vec<String>, Vec<String>) {
        let caret = main.find('|').unwrap();
        let main = main.replacen('|', "", 1);
        let mut all = files.to_vec();
        all.push(("Main.kt", &main));
        let (dir, index) = project(&all);
        let found = candidates(&index, "Main.kt", &main, caret);
        let titles = found.iter().map(|c| c.title.clone()).collect();
        let made = found
            .iter()
            .map(|c| {
                let mut text = std::fs::read_to_string(dir.join(&c.path)).unwrap();
                text.replace_range(c.range.clone(), &c.replacement);
                text
            })
            .collect();
        std::fs::remove_dir_all(dir).ok();
        (titles, made)
    }

    #[test]
    fn creates_in_a_function() {
        let (titles, made) = run(&[], "fun test(n: Int): Int {\n    val i = 1\n    return fo|o\n}\n");
        assert_eq!(titles, ["Create local variable 'foo'", "Create parameter 'foo'", "Create property 'foo'"]);
        assert_eq!(made[0], "fun test(n: Int): Int {\n    val i = 1\n    val foo = 0\n    return foo\n}\n");
        assert_eq!(made[1], "fun test(n: Int, foo: Int): Int {\n    val i = 1\n    return foo\n}\n");
        assert_eq!(made[2], "val foo: Int\n\nfun test(n: Int): Int {\n    val i = 1\n    return foo\n}\n");
    }

    #[test]
    fn declares_a_var_for_an_assignment() {
        let (titles, made) = run(&[], "class A {\n    fun test(n: Int) {\n        fo|o = n + 1\n    }\n}\n");
        assert_eq!(titles, ["Create local variable 'foo'", "Create parameter 'foo'", "Create property 'foo' as constructor parameter", "Create property 'foo'"]);
        assert_eq!(made[0], "class A {\n    fun test(n: Int) {\n        var foo = n + 1\n    }\n}\n");
        assert_eq!(made[1], "class A {\n    fun test(n: Int, foo: Int) {\n        foo = n + 1\n    }\n}\n");
        assert_eq!(made[2], "class A(var foo: Int) {\n    fun test(n: Int) {\n        foo = n + 1\n    }\n}\n");
        assert_eq!(made[3], "class A {\n    private var foo: Int\n\n    fun test(n: Int) {\n        foo = n + 1\n    }\n}\n");
    }

    #[test]
    fn takes_the_type_from_the_use() {
        for (body, local) in [
            ("if (fo|o) {}", "val foo = false"),
            ("val s: String = fo|o", "val foo = \"\""),
            ("println(\"$fo|o\")", "val foo = \"\""),
            ("val x = fo|o", "val foo = null"),
            ("take(fo|o)", "val foo: List<Int> = TODO()"),
        ] {
            let (_, made) = run(&[("Take.kt", "fun take(all: List<Int>) {}\n")], &format!("fun test() {{\n    {body}\n}}\n"));
            assert!(made[0].contains(&format!("    {local}\n")), "{body}: {}", made[0]);
        }
    }

    #[test]
    fn puts_the_constructor_parameter_and_property_with_the_others() {
        let main = "class A(\n    val a: Int,\n) {\n    val b = 1\n\n    fun test(): Int = fo|o\n}\n";
        let (titles, made) = run(&[], main);
        assert_eq!(titles, ["Create parameter 'foo'", "Create property 'foo' as constructor parameter", "Create property 'foo'"]);
        assert!(made[1].starts_with("class A(\n    val a: Int,\n    val foo: Int\n)"), "{}", made[1]);
        assert!(made[2].contains("    val b = 1\n    private val foo: Int\n\n    fun test"), "{}", made[2]);
    }

    #[test]
    fn offers_nothing_for_what_resolves() {
        let other = ("Other.kt", "val shared = 1\nclass Base {\n    val inherited = 2\n}\n");
        for main in [
            "fun test() {\n    val a = share|d\n}\n",
            "class A : Base() {\n    fun m() = inher|ited\n}\n",
            "fun test(n: Int) = |n\n",
            "fun test() {\n    listOf(1).forEach { i|t }\n}\n",
            "fun test() {\n    for (x in 0..1) |x\n}\n",
            "fun test(b: Base) {\n    b.inher|ited\n}\n",
            "fun test() {\n    take(na|me = 1)\n}\n",
            "fun test() {\n    val a = and|roid.os.Build.ID\n}\n",
            "fun te|st() {}\n",
        ] {
            assert_eq!(run(&[other], main).0, Vec::<String>::new(), "{main}");
        }
    }

    #[test]
    fn guesses_nothing_without_the_declarations() {
        let proto = ("prefs.proto", "message UserPreferences {\n}\n");
        for main in [
            // A lambda of an imported function the index doesn't have.
            "import a.b.Canvas\n\nfun test() {\n    Canvas { radi|us }\n}\n",
            // A receiver whose class isn't known.
            "import org.gradle.api.Project\n\nfun Project.test() {\n    exten|sions\n}\n",
            // Infix functions and catch parameters aren't variables.
            "fun test() {\n    1 unt|il 2\n}\n",
            "fun test() {\n    try {} catch (er|ror: Exception) {}\n}\n",
        ] {
            assert_eq!(run(&[proto], main).0, Vec::<String>::new(), "{main}");
        }
        // What the build generates from the `.proto`.
        assert_eq!(run(&[proto], "fun test() {\n    userPre|ferences\n}\n").0, Vec::<String>::new());
    }

    #[test]
    fn creates_member_and_extension_properties() {
        let user = ("User.kt", "class User {\n    val name = \"\"\n}\n\nobject Config\n");
        let (titles, made) = run(&[user], "fun test(user: User) {\n    val a: Int = user.ag|e\n}\n");
        assert_eq!(titles, ["Create member property 'User.age'", "Create extension property 'User.age'"]);
        assert!(made[0].starts_with("class User {\n    val name = \"\"\n    val age: Int\n}\n"), "{}", made[0]);
        assert!(made[1].ends_with("}\n\nprivate val User.age: Int\n    get() = TODO(\"Not yet implemented\")\n"), "{}", made[1]);

        let (_, made) = run(&[user], "fun test(user: User) {\n    user.titl|e = \"x\"\n}\n");
        assert!(made[0].contains("    lateinit var title: String\n"), "{}", made[0]);

        let (titles, made) = run(&[user], "fun test() {\n    val a: Int = User.cou|nt\n    Config.po|rt = 1\n}\n");
        assert_eq!(titles, ["Create member property 'User.Companion.count'"]);
        assert!(made[0].contains("    companion object {\n        val count: Int\n    }\n}"), "{}", made[0]);
    }
}
