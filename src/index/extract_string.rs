//! Extract string resource on a Kotlin / Java string literal, as Android
//! Studio's `AndroidAddStringResourceAction` (Java) and
//! `KotlinAndroidAddStringResource` offer it: the literal, its text, and
//! what reads the new string where it was (`getString(R.string.x)` in a
//! Context or Fragment, through the view's context in a View, else
//! through a `context` the user names; `stringResource` in Compose).

use super::symbols::NodeAt;
use std::ops::Range;

use tree_sitter::Node;

use super::catches::{Classes, Finder, bare_type, enclosing_class_node, find_class, lang_of};
use super::lang::Lang;
use super::symbols;
use super::types::super_names;

/// Where the literal is, for what reads the string there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Receiver {
    /// Code that composes: Compose's `stringResource`.
    Composable,
    /// A Context (Activity, Service, Application…) or Fragment: its own
    /// `getString`.
    Context,
    /// A View: its context's.
    View,
    /// Anywhere else: a context the user names.
    Other,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Literal {
    /// The literal with its quotes.
    pub range: Range<usize>,
    /// Its text, the language's escapes of quotes, backslashes and `$`
    /// read (`\n` stays, as strings.xml writes it).
    pub value: String,
    pub receiver: Receiver,
}

/// The Android classes with a `getString` of their own: Context's
/// subclasses and the Fragments.
const CONTEXTS: &[&str] = &[
    "Context", "ContextWrapper", "ContextThemeWrapper", "Activity", "ComponentActivity", "FragmentActivity", "AppCompatActivity", "ListActivity", "PreferenceActivity",
    "Service", "IntentService", "LifecycleService", "JobService", "Application", "MultiDexApplication", "Fragment", "DialogFragment", "ListFragment",
    "PreferenceFragmentCompat", "BottomSheetDialogFragment", "AppCompatDialogFragment",
];

/// The literal at `offset` that can become a string resource.
pub fn literal_at(lang: Lang, text: &str, offset: usize, classes: Classes) -> Option<Literal> {
    let tree = symbols::parse(lang, text)?;
    let mut node = tree.root_node().node_at(offset, offset)?;
    while node.kind() != "string_literal" {
        node = node.parent()?;
    }
    let raw = &text[node.byte_range()];
    // Not a Java text block, a raw string, a Kotlin template or "".
    if raw.starts_with("\"\"\"") || raw.len() <= 2 || has_template(node) {
        return None;
    }
    // Not an annotation's argument: it must be a constant.
    if ancestors(node).any(|n| matches!(n.kind(), "annotation" | "marker_annotation" | "file_annotation")) {
        return None;
    }
    let value = unescape(&raw[1..raw.len() - 1]);
    let receiver = if lang == Lang::Kotlin && composing(node, text) { Receiver::Composable } else { receiver(node, text, classes) };
    Some(Literal { range: node.byte_range(), value, receiver })
}

fn ancestors(node: Node) -> impl Iterator<Item = Node> {
    std::iter::successors(node.parent(), |n| n.parent())
}

/// Calls whose lambda doesn't compose.
const NOT_COMPOSING: &[&str] = &[
    "LaunchedEffect", "DisposableEffect", "SideEffect", "remember", "rememberSaveable", "rememberUpdatedState", "derivedStateOf", "produceState", "snapshotFlow", "launch", "async", "clickable", "combinedClickable",
    "toggleable", "selectable", "pointerInput", "semantics", "clearAndSetSemantics", "Canvas", "drawBehind", "drawWithContent", "drawWithCache", "graphicsLayer", "onGloballyPositioned", "onSizeChanged",
];

/// Whether code at `node` composes, so it may call `stringResource`: in a
/// `@Composable` function or `setContent`, not in a callback or an effect.
fn composing(node: Node, text: &str) -> bool {
    !ancestors(node).filter(|n| n.kind() == "lambda_literal").any(|lambda| {
        let head = text[..lambda.start_byte()].trim_end();
        match head.strip_suffix('=') {
            // `onClick = {`: a callback.
            Some(name) => word_at_end(name).strip_prefix("on").is_some_and(|rest| rest.starts_with(char::is_uppercase)),
            None => NOT_COMPOSING.contains(&word_at_end(before_arguments(head))),
        }
    }) && super::compose::composable(node, text)
}

/// `head` without the argument list it ends with.
fn before_arguments(head: &str) -> &str {
    if !head.ends_with(')') {
        return head;
    }
    let mut depth = 0;
    for (at, c) in head.char_indices().rev() {
        match c {
            ')' => depth += 1,
            '(' => {
                depth -= 1;
                if depth == 0 {
                    return head[..at].trim_end();
                }
            }
            _ => {}
        }
    }
    head
}

fn word_at_end(text: &str) -> &str {
    let text = text.trim_end();
    &text[text.trim_end_matches(|c: char| c.is_alphanumeric() || c == '_').len()..]
}

fn has_template(node: Node) -> bool {
    let mut c = node.walk();
    node.named_children(&mut c).any(|n| matches!(n.kind(), "interpolated_expression" | "interpolated_identifier"))
}

fn unescape(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\' {
            if let Some(&next @ ('"' | '\'' | '\\' | '$')) = chars.peek() {
                out.push(next);
                chars.next();
                continue;
            }
        }
        out.push(c);
    }
    out
}

/// The enclosing class's superclasses, followed through the project's
/// classes: a Context or Fragment, a View, or neither.
fn receiver(node: Node, text: &str, classes: Classes) -> Receiver {
    let Some(class) = enclosing_class_node(node) else { return Receiver::Other };
    let finder = Finder { classes, own: text };
    let mut names: Vec<(String, String)> = super_names(class, text).into_iter().map(|n| (n, text.to_owned())).collect();
    let mut seen = 0;
    while let Some((name, context)) = names.pop() {
        seen += 1;
        if seen > 24 {
            break;
        }
        let simple = bare_type(&name).rsplit('.').next().unwrap_or(&name).to_owned();
        if CONTEXTS.contains(&simple.as_str()) {
            return Receiver::Context;
        }
        if simple == "View" || simple == "ViewGroup" || simple.ends_with("View") || simple.ends_with("Layout") || simple.ends_with("Button") {
            return Receiver::View;
        }
        // A project class: its own superclasses.
        let qualified = finder.qualify(&simple, &context);
        let Some(file) = finder.class_text(&qualified, &context) else { continue };
        let Some(tree) = symbols::parse(lang_of(&file), &file) else { continue };
        let Some(found) = find_class(tree.root_node(), &file, &simple) else { continue };
        names.extend(super_names(found, &file).into_iter().map(|n| (n, file.clone())));
    }
    Receiver::Other
}

/// What replaces the literal, and the part of it to select (the
/// `context` to name) when there's one.
pub fn reference(kotlin: bool, receiver: Receiver, name: &str) -> (String, Option<Range<usize>>) {
    let field = format!("R.string.{name}");
    match receiver {
        Receiver::Composable => (format!("stringResource({field})"), None),
        Receiver::Context => (format!("getString({field})"), None),
        Receiver::View if kotlin => (format!("context.getString({field})"), None),
        Receiver::View => (format!("getContext().getString({field})"), None),
        Receiver::Other => (format!("context.getString({field})"), Some(0.."context".len())),
    }
}

/// What the replacement needs imported besides the module's `R`.
pub fn imports(receiver: Receiver) -> Option<&'static str> {
    (receiver == Receiver::Composable).then_some("androidx.compose.ui.res.stringResource")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(lang: Lang, text: &str, needle: &str, classes: Classes) -> Option<Literal> {
        literal_at(lang, text, text.find(needle).unwrap(), classes)
    }

    #[test]
    fn finds_a_literal_in_an_activity() {
        let none: Classes = &|_| Vec::new();
        let text = "class Main : AppCompatActivity() {\n    fun f() { title = \"Say \\\"hi\\\" \\$5\\n\" }\n}\n";
        let l = at(Lang::Kotlin, text, "Say", none).unwrap();
        assert_eq!(&text[l.range.clone()], "\"Say \\\"hi\\\" \\$5\\n\"");
        assert_eq!(l.value, "Say \"hi\" $5\\n");
        assert_eq!(l.receiver, Receiver::Context);
        let java = "public class Main extends Activity {\n    void f() { setTitle(\"Hello\"); }\n}\n";
        assert_eq!(at(Lang::Java, java, "Hello", none).unwrap().receiver, Receiver::Context);
    }

    #[test]
    fn follows_project_superclasses() {
        let classes: Classes = &|name| match name {
            "BaseActivity" => vec!["package a\nopen class BaseActivity : FragmentActivity()\n".to_owned()],
            "Badge" => vec!["package a\nopen class Badge(c: Context) : AppCompatTextView(c)\n".to_owned()],
            _ => Vec::new(),
        };
        let text = "package a\nclass Main : BaseActivity() { val a = \"A\" }\nclass Big(c: Context) : Badge(c) { val b = \"B\" }\nclass Plain { val c = \"C\" }\n";
        assert_eq!(at(Lang::Kotlin, text, "\"A\"", classes).unwrap().receiver, Receiver::Context);
        assert_eq!(at(Lang::Kotlin, text, "\"B\"", classes).unwrap().receiver, Receiver::View);
        assert_eq!(at(Lang::Kotlin, text, "\"C\"", classes).unwrap().receiver, Receiver::Other);
    }

    #[test]
    fn leaves_templates_annotations_and_empty_strings() {
        let none: Classes = &|_| Vec::new();
        let text = "@Suppress(\"x\")\nfun f(n: Int) { val a = \"n = $n\"; val b = \"\"; val c = \"\"\"raw\"\"\" }\n";
        assert!(at(Lang::Kotlin, text, "\"x\"", none).is_none());
        assert!(at(Lang::Kotlin, text, "n = ", none).is_none());
        assert!(at(Lang::Kotlin, text, "\"\";", none).is_none());
        assert!(at(Lang::Kotlin, text, "raw", none).is_none());
    }

    #[test]
    fn writes_the_reference() {
        assert_eq!(reference(true, Receiver::Context, "hi"), ("getString(R.string.hi)".to_owned(), None));
        assert_eq!(reference(true, Receiver::View, "hi").0, "context.getString(R.string.hi)");
        assert_eq!(reference(false, Receiver::View, "hi").0, "getContext().getString(R.string.hi)");
        assert_eq!(reference(false, Receiver::Other, "hi"), ("context.getString(R.string.hi)".to_owned(), Some(0..7)));
    }

    #[test]
    fn composable_code_reads_with_string_resource() {
        let none = |_: &str| Vec::new();
        let text = "@Composable\nfun Bar(context: Context, title: String = \"d\") {\n    Text(\"a\")\n    Button(onClick = { toast(\"b\") }) { Text(\"c\") }\n    LaunchedEffect(Unit) { log(\"e\") }\n    Box(Modifier.clickable { log(\"f\") }) { listOf(1).forEach { Text(\"g\") } }\n}\nfun plain() { log(\"h\") }";
        let receiver = |literal: &str| literal_at(Lang::Kotlin, text, text.find(literal).unwrap() + 1, &none).unwrap().receiver;
        for literal in ["\"a\"", "\"c\"", "\"d\"", "\"g\""] {
            assert_eq!(receiver(literal), Receiver::Composable, "{literal}");
        }
        for literal in ["\"b\"", "\"e\"", "\"f\"", "\"h\""] {
            assert_eq!(receiver(literal), Receiver::Other, "{literal}");
        }
        assert_eq!(reference(true, Receiver::Composable, "hi"), ("stringResource(R.string.hi)".to_owned(), None));
    }
}
