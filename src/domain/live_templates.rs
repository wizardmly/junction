//! Live Templates, as IntelliJ's: type an abbreviation and press Tab. The
//! built-in Kotlin and Java templates (from IntelliJ's Kotlin.xml and
//! Java.xml: names, texts, variables, contexts, descriptions), their
//! expansion re-indented as IntelliJ's reformat does, and the template
//! session: Tab / Enter from one variable to the next, a variable's copies
//! following as it is typed, Escape or the last Tab ending at `$END$`.
//! Variables IntelliJ computes from the code (`suggestIndexName()`,
//! `iterableComponentType(…)`) start from their usual values.

use std::borrow::Cow;
use std::ops::Range;
use std::sync::RwLock;

use serde::{Deserialize, Serialize};

type Text = Cow<'static, str>;

const fn s(text: &'static str) -> Text {
    Cow::Borrowed(text)
}

/// Where a template applies.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Context {
    /// A statement in a function body.
    Statement,
    /// An expression (in a function body).
    Expression,
    /// A class body: a member declaration.
    Class,
    /// Kotlin: the file's top level.
    TopLevel,
    /// Kotlin: an `object` body.
    Object,
    /// Java: after an `if`'s block (else-if).
    Else,
    /// Inside a comment.
    Comment,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Var {
    pub name: Text,
    pub default: Text,
    /// Tab stops at it.
    pub stop: bool,
    /// Follows another variable (`escapeString(EXPR)`, `PARAM`).
    pub copy_of: Option<Text>,
    /// Worked out from the code where the template expands (IntelliJ's
    /// `className()`, `suggestIndexName()`, `variableOfType(…)`…); the
    /// default when nothing fits.
    pub computed: Option<Computed>,
    /// Skip if defined: no stop when the expression gives a value.
    pub skip: bool,
}

/// What a variable's value is worked out from, as IntelliJ's template
/// expressions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Computed {
    /// `className()` / `kotlinClassName()`.
    ClassName,
    /// Android's `logm` script: the function's name and its parameters'
    /// values, as a Kotlin (true) or Java string.
    LogCall(bool),
    /// Android's `logt` scripts: the file's name without its extension, or
    /// the class's, cut to the 23 characters a log tag may have.
    LogTagFile,
    LogTagClass,
    /// Android's `const` script: `new Random().nextInt(1000)`.
    Random,
    /// `methodName()` / `kotlinFunctionName()`.
    MethodName,
    /// Java soutp's `parameterInfo()`: `"a = " + a + ", b = " + b`.
    ParameterInfo,
    /// Kotlin soutp's `functionParameters()` script: `a = [${a}], b = [${b}]`.
    KotlinParameters,
    /// `suggestIndexName()`: `i`, `j`, `k`… not yet used here.
    IndexName,
    /// `variableOfType(…)` / `arrayVariable()` / `kotlinVariable()`: the
    /// nearest variable here of that kind.
    VariableOf(Kind),
    /// `componentTypeOf(V)` / `iterableComponentType(V)` /
    /// `guessElementType(V)`: the element type of variable V's value.
    ElementOf(&'static str),
    /// `typeParameterOf(V, "n")`: the nth type argument of variable V's type.
    TypeArgument(&'static str, usize),
    /// `subtypes(typeOfVariable(V))`: the type of variable V (the first of
    /// IntelliJ's choices).
    TypeOf(&'static str),
    /// `suggestVariableName()` for a variable of the type in variable T:
    /// `s` for a String, `address` for an Address, not a name used here.
    NameFor(&'static str),
    /// `componentTypeOf(expectedType())`: the element type of the array
    /// the place expects (`String[] a = …` → `String`).
    ExpectedElement,
    /// `rightSideType()` of `V.iterator()`: `java.util.Iterator<E>` for
    /// a collection V of E.
    IteratorOf(&'static str),
    /// `date()` / `date("yyyy-MM-dd")`, `time()` / `time("HH:mm")`: now,
    /// in the Java pattern (empty: IntelliJ's short format).
    Date(&'static str),
    Time(&'static str),
    /// `user()`: the system user's name.
    User,
    /// `fileName()` / `fileNameWithoutExtension()`.
    FileName,
    FileNameWithoutExtension,
    /// `currentPackage()`.
    CurrentPackage,
    /// `lineNumber()`: the 1-based line the template expands on.
    LineNumber,
    /// `clipboard()`: the clipboard's text.
    Clipboard,
    /// `methodReturnType()`: the enclosing method's return type.
    MethodReturnType,
    /// `filePath()` / `fileRelativePath()` (from the project's root).
    FilePath,
    FileRelativePath,
    /// `complete()` / `completeSmart()` / `classNameComplete()`: no
    /// value; code completion opens when the variable is reached.
    Complete,
    /// `descendantClassesEnum("Base")`: the classes deriving from Base to
    /// pick from, the first by default; with `true` the abstract classes
    /// and interfaces are left out (its third argument is `"false"`).
    Descendants(&'static str, bool),
    /// `methodParameterTypes()`: the enclosing method's parameter types,
    /// as IntelliJ's ListResult prints them (`[String, int]`).
    ParameterTypes,
    /// `iterableVariable()`: the nearest array or collection here, or a
    /// map's `m.keySet()`.
    IterableVariable,
    /// `castToLeftSideType()`: `(Type)` when the right side's type doesn't
    /// fit the left side's; the template's own right side isn't typed
    /// yet, so empty (what IntelliJ gives when it fits).
    CastToLeftSide,
    /// `annotated("pkg.Annotation")`: the classes (qualified) and members
    /// carrying that annotation to pick from, the first by default.
    Annotated(&'static str),
    /// Kotlin's `anonymousSuper()`: the type the place expects, for
    /// `object : Type { }`.
    AnonymousSuper,
    /// `camelCase(V)`, `snakeCase(V)`…: variable V's value recased.
    Case(Case, &'static str),
    /// An expression that composes others (`concat(…)`,
    /// `regularExpression(…)`, `capitalize(fileNameWithoutExtension())`…),
    /// as written: worked out by [`evaluate`].
    Script(&'static str),
}

/// IntelliJ's text-case template functions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Case {
    /// `camelCase("foo-bar baz")` → `fooBarBaz`.
    Camel,
    Capitalize,
    Decapitalize,
    /// `snakeCase` → `foo_bar`.
    Snake,
    /// `lowercaseAndDash` → `foo-bar`.
    LowerDash,
    /// `capitalizeAndUnderscore` → `FOO_BAR`.
    UpperUnderscore,
    /// `spaceSeparated` → `foo bar`.
    Spaced,
    Lower,
    Upper,
}

/// The words of an identifier or phrase: split at `_`, `-`, spaces and
/// camel humps (`fooBar_baz` → foo, Bar, baz).
fn words(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut prev_lower = false;
    for c in text.chars() {
        if c == '_' || c == '-' || c.is_whitespace() || c == '.' {
            if !current.is_empty() {
                out.push(std::mem::take(&mut current));
            }
            prev_lower = false;
            continue;
        }
        if c.is_uppercase() && prev_lower && !current.is_empty() {
            out.push(std::mem::take(&mut current));
        }
        prev_lower = c.is_lowercase() || c.is_ascii_digit();
        current.push(c);
    }
    if !current.is_empty() {
        out.push(current);
    }
    out
}

pub fn recase(case: Case, text: &str) -> String {
    let capital = |w: &str| {
        let mut c = w.chars();
        c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
    };
    let lower: Vec<String> = words(text).iter().map(|w| w.to_lowercase()).collect();
    match case {
        Case::Camel => lower.iter().enumerate().map(|(i, w)| if i == 0 { w.clone() } else { capital(w) }).collect(),
        Case::Capitalize => capital(text),
        Case::Decapitalize => {
            let mut c = text.chars();
            c.next().map_or(String::new(), |f| f.to_lowercase().chain(c).collect())
        }
        Case::Snake => lower.join("_"),
        Case::LowerDash => lower.join("-"),
        Case::UpperUnderscore => lower.join("_").to_uppercase(),
        Case::Spaced => words(text).join(" "),
        Case::Lower => text.to_lowercase(),
        Case::Upper => text.to_uppercase(),
    }
}

/// A Java date pattern (`yyyy-MM-dd HH:mm`) as chrono's.
fn chrono_pattern(java: &str) -> String {
    let mut out = String::new();
    let chars: Vec<char> = java.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let run = chars[i..].iter().take_while(|&&x| x == c).count();
        let piece = match (c, run) {
            ('y', 2) => "%y".to_owned(),
            ('y', _) => "%Y".to_owned(),
            ('M', 1) => "%-m".to_owned(),
            ('M', 2) => "%m".to_owned(),
            ('M', 3) => "%b".to_owned(),
            ('M', _) => "%B".to_owned(),
            ('d', 1) => "%-d".to_owned(),
            ('d', _) => "%d".to_owned(),
            ('H', 1) => "%-H".to_owned(),
            ('H', _) => "%H".to_owned(),
            ('h', 1) => "%-I".to_owned(),
            ('h', _) => "%I".to_owned(),
            ('m', _) => "%M".to_owned(),
            ('s', _) => "%S".to_owned(),
            ('a', _) => "%p".to_owned(),
            ('E', 1..=3) => "%a".to_owned(),
            ('E', _) => "%A".to_owned(),
            ('%', _) => "%%".repeat(run),
            _ => chars[i..i + run].iter().collect(),
        };
        out.push_str(&piece);
        i += run;
    }
    out
}

/// The kinds of variable `variableOfType` looks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Any,
    Array,
    /// Arrays and collections.
    Iterable,
    List,
    Map,
    /// `double` and the other numbers.
    Number,
    /// Not a Java primitive (`variableOfType("java.lang.Object")`).
    Object,
    /// `java.util.Collection`s (not arrays).
    Collection,
}

impl Kind {
    /// Whether a variable of `ty` (as written: `int[]`, `List<String>`,
    /// `IntArray`) is of this kind.
    pub fn matches(self, ty: &str) -> bool {
        let base = ty.split('<').next().unwrap_or(ty).trim().trim_end_matches('?');
        let base = base.rsplit('.').next().unwrap_or(base);
        let array = ty.trim_end().ends_with("[]") || base == "Array" || (base.ends_with("Array") && base.len() > 5 && base != "JSONArray");
        let collection = ["List", "Set", "Collection", "Iterable", "Queue", "Deque", "Sequence"].iter().any(|c| base.ends_with(c)) || base.ends_with("Vector");
        match self {
            Kind::Any => true,
            Kind::Array => array,
            Kind::Iterable => array || collection,
            Kind::List => base.ends_with("List"),
            Kind::Map => base.ends_with("Map"),
            Kind::Number => matches!(base, "int" | "long" | "double" | "float" | "short" | "byte" | "Int" | "Long" | "Double" | "Float" | "Short" | "Byte" | "Integer"),
            Kind::Object => array || !matches!(base, "int" | "long" | "double" | "float" | "short" | "byte" | "char" | "boolean" | ""),
            Kind::Collection => !array && collection && base != "Iterable" && base != "Sequence",
        }
    }
}

/// What the code around a template's place declares: the enclosing class
/// and function, the function's parameters and the locals before the
/// place, nearest last, with their types as written (empty if unknown).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Scope {
    pub class_name: String,
    pub method_name: String,
    pub parameters: Vec<(String, String)>,
    pub variables: Vec<(String, String)>,
    /// The class's fields (Kotlin properties), farthest of all.
    pub fields: Vec<(String, String)>,
    /// The type the place expects (a declaration's, a return's), as
    /// written; empty if none.
    pub expected: String,
    /// The file's name, its package, the 1-based line the template
    /// expands on and the clipboard's text, for `fileName()` and the like.
    pub file_name: String,
    pub package: String,
    pub line: usize,
    pub clipboard: String,
    /// The enclosing method's return type as written; empty if none.
    pub return_type: String,
    /// The file's absolute path and its path from the project's root.
    pub file_path: String,
    pub relative_path: String,
    /// For `descendantClassesEnum(…)`: the classes deriving from each
    /// base class the template names (whether only the concrete ones),
    /// as the editor found them.
    pub descendants: Vec<(String, bool, Vec<String>)>,
    /// For `annotated(…)`: what carries each annotation the template
    /// names, as the editor found it.
    pub annotated: Vec<(String, Vec<String>)>,
}

/// The element type of a type as written: `int[]` → `int`,
/// `List<String>` → `String`, `IntArray` → `Int`.
pub fn element_type(ty: &str) -> Option<String> {
    let ty = ty.trim().trim_end_matches('?');
    if let Some(inner) = ty.strip_suffix("[]") {
        return Some(inner.trim().to_owned());
    }
    if let Some(args) = type_arguments(ty) {
        let last = if ty.split('<').next().is_some_and(|b| b.trim().ends_with("Map")) { args.get(1) } else { args.last() };
        return last.map(|a| a.trim_start_matches("out ").trim_start_matches("? extends ").trim().to_owned());
    }
    let base = ty.rsplit('.').next().unwrap_or(ty);
    match base {
        "IntArray" | "LongArray" | "ShortArray" | "ByteArray" | "CharArray" | "FloatArray" | "DoubleArray" | "BooleanArray" => Some(base.trim_end_matches("Array").to_owned()),
        _ => None,
    }
}

/// The type arguments of `A<B, C<D>>`: [B, C<D>].
fn type_arguments(ty: &str) -> Option<Vec<String>> {
    let open = ty.find('<')?;
    let inner = ty[open + 1..].strip_suffix('>')?;
    let mut out = Vec::new();
    let (mut depth, mut start) = (0, 0);
    for (i, c) in inner.char_indices() {
        match c {
            '<' => depth += 1,
            '>' => depth -= 1,
            ',' if depth == 0 => {
                out.push(inner[start..i].trim().to_owned());
                start = i + 1;
            }
            _ => {}
        }
    }
    out.push(inner[start..].trim().to_owned());
    Some(out)
}

impl Scope {
    /// Every variable here, nearest first.
    fn nearest(&self) -> impl Iterator<Item = &(String, String)> {
        self.variables.iter().rev().chain(self.parameters.iter().rev()).chain(self.fields.iter())
    }

    fn type_of(&self, name: &str) -> Option<&str> {
        self.nearest().find(|(n, _)| n == name).map(|(_, t)| t.as_str())
    }
}

/// The template with its computed variables' defaults worked out for
/// `scope` (those that find nothing keep theirs).
pub fn resolved(template: &Template, scope: &Scope) -> Template {
    // Twice, for those that use a variable after them (itco's ITER is
    // named for ITER_TYPE).
    let mut values: Vec<(String, String)> = Vec::new();
    let mut vars: Vec<Var> = Vec::new();
    for _ in 0..2 {
        let earlier = std::mem::take(&mut values);
        vars.clear();
        for v in template.vars.iter() {
            let known: Vec<(String, String)> = values.iter().chain(earlier.iter().filter(|(n, _)| *n != v.name)).cloned().collect();
            let value = v.computed.and_then(|c| compute(c, scope, &known));
            // Skip if defined: worked out, nothing to fill in.
            let stop = v.stop && !(v.skip && value.is_some());
            let default = value.map(Cow::Owned).unwrap_or_else(|| v.default.clone());
            values.push((v.name.to_string(), default.to_string()));
            vars.push(Var { default, stop, ..v.clone() });
        }
    }
    Template { vars: Cow::Owned(vars), ..template.clone() }
}

/// The values a person's template's `enum("a", "b")` variables pick
/// from, by variable.
pub fn choice_variables(template: &Template) -> Vec<(String, Vec<String>)> {
    let custom = CUSTOM.read().unwrap();
    let Some(user) = custom.user.iter().find(|u| u.abbreviation == *template.name && u.text == *template.value) else { return Vec::new() };
    user.expressions
        .iter()
        .filter_map(|(name, e)| match parse_expression(e)? {
            Expression::Choices(values) => Some((name.clone(), values)),
            _ => None,
        })
        .collect()
}

/// The base classes a template's `descendantClassesEnum("Base")`
/// variables derive from, for the editor to find their subclasses.
pub fn descendant_bases(template: &Template) -> Vec<(&'static str, bool)> {
    let mut out = Vec::new();
    for v in template.vars.iter() {
        if let Some(Computed::Descendants(base, concrete)) = v.computed
            && !out.contains(&(base, concrete))
        {
            out.push((base, concrete));
        }
    }
    out
}

/// The `descendantClassesEnum(…)` and `annotated(…)` variables and what
/// to pick from, found in `scope`.
pub fn descendant_choices(template: &Template, scope: &Scope) -> Vec<(String, Vec<String>)> {
    template
        .vars
        .iter()
        .filter_map(|v| match v.computed {
            Some(Computed::Descendants(base, concrete)) => scope.descendants.iter().find(|(b, c, _)| *b == base && *c == concrete).map(|(_, _, l)| (v.name.to_string(), l.clone())),
            Some(Computed::Annotated(a)) => scope.annotated.iter().find(|(b, _)| *b == a).map(|(_, l)| (v.name.to_string(), l.clone())),
            _ => None,
        })
        .collect()
}

/// The annotations a template's `annotated("…")` variables name, for the
/// editor to find what carries them.
pub fn annotation_names(template: &Template) -> Vec<&'static str> {
    let mut out = Vec::new();
    for v in template.vars.iter() {
        if let Some(Computed::Annotated(a)) = v.computed
            && !out.contains(&a)
        {
            out.push(a);
        }
    }
    out
}

/// Whether each of the template's variables opens code completion when
/// reached (`complete()` and the like), by name.
pub fn completion_variables(template: &Template) -> Vec<&str> {
    template.vars.iter().filter(|v| v.computed == Some(Computed::Complete)).map(|v| &*v.name).collect()
}

/// The variables whose value is `subtypes(…)`: their type and, as
/// IntelliJ's SubtypesMacro lists them, its subclasses to pick from.
pub fn subtype_variables(template: &Template) -> Vec<(&str, &str)> {
    template.vars.iter().filter(|v| matches!(v.computed, Some(Computed::TypeOf(_))) && !v.default.is_empty()).map(|v| (&*v.name, &*v.default)).collect()
}

fn compute(c: Computed, scope: &Scope, values: &[(String, String)]) -> Option<String> {
    let value_of = |name: &str| values.iter().find(|(n, _)| n == name).map(|(_, v)| v.as_str());
    let non_empty = |s: &str| (!s.is_empty()).then(|| s.to_owned());
    match c {
        Computed::ClassName => non_empty(&scope.class_name),
        Computed::LogCall(kotlin) => {
            let parts: Vec<String> = scope
                .parameters
                .iter()
                .map(|(n, _)| if kotlin { format!("{n} = ${n}") } else { format!("{n} = [\" + {n} + \"]") })
                .collect();
            let with = if parts.is_empty() { String::new() } else { format!(" with: {}", parts.join(", ")) };
            Some(format!("\"{}() called{with}\"", scope.method_name))
        }
        Computed::LogTagFile => non_empty(scope.file_name.rsplit_once('.').map_or(scope.file_name.as_str(), |(n, _)| n)).map(|n| n.chars().take(23).collect()),
        Computed::LogTagClass => non_empty(&scope.class_name).map(|n| n.chars().take(23).collect()),
        Computed::Random => Some((std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.subsec_nanos()) / 1000 % 1000).to_string()),
        Computed::MethodName => non_empty(&scope.method_name),
        Computed::ParameterInfo => {
            let parts: Vec<String> = scope.parameters.iter().enumerate().map(|(i, (n, _))| format!("\"{}{n} = \" + {n}", if i == 0 { "" } else { ", " })).collect();
            Some(parts.join(" + "))
        }
        Computed::KotlinParameters => Some(scope.parameters.iter().map(|(n, _)| format!("{n} = [${{{n}}}]")).collect::<Vec<_>>().join(", ")),
        Computed::IndexName => {
            let used = |n: &str| scope.nearest().any(|(v, _)| v == n);
            ["i", "j", "k", "l", "m", "n"].into_iter().find(|n| !used(n)).map(str::to_owned)
        }
        Computed::VariableOf(kind) => scope.nearest().find(|(_, t)| kind == Kind::Any || kind.matches(t)).map(|(n, _)| n.clone()),
        Computed::ElementOf(var) => {
            let ty = scope.type_of(value_of(var)?)?;
            element_type(ty)
        }
        Computed::TypeArgument(var, n) => type_arguments(scope.type_of(value_of(var)?)?)?.get(n).cloned(),
        Computed::TypeOf(var) => non_empty(scope.type_of(value_of(var)?)?),
        Computed::NameFor(var) => {
            let base = name_for_type(value_of(var)?)?;
            let used = |n: &str| scope.nearest().any(|(v, _)| v == n) || values.iter().any(|(_, v)| v == n);
            (0..).map(|i| if i == 0 { base.clone() } else { format!("{base}{i}") }).find(|n| !used(n))
        }
        Computed::ExpectedElement => scope.expected.trim().strip_suffix("[]").map(|t| t.trim().to_owned()),
        Computed::IteratorOf(var) => element_type(scope.type_of(value_of(var)?)?).map(|e| format!("java.util.Iterator<{e}>")),
        Computed::Date(pattern) => Some(chrono::Local::now().format(&if pattern.is_empty() { "%-m/%-d/%y".to_owned() } else { chrono_pattern(pattern) }).to_string()),
        Computed::Time(pattern) => Some(chrono::Local::now().format(&if pattern.is_empty() { "%-I:%M %p".to_owned() } else { chrono_pattern(pattern) }).to_string()),
        Computed::User => std::env::var("USER").or_else(|_| std::env::var("USERNAME")).ok().filter(|u| !u.is_empty()),
        Computed::FileName => non_empty(&scope.file_name),
        Computed::FileNameWithoutExtension => non_empty(scope.file_name.rsplit_once('.').map_or(scope.file_name.as_str(), |(n, _)| n)),
        Computed::CurrentPackage => non_empty(&scope.package),
        Computed::LineNumber => (scope.line > 0).then(|| scope.line.to_string()),
        Computed::Clipboard => non_empty(&scope.clipboard),
        Computed::MethodReturnType => non_empty(scope.return_type.trim()),
        Computed::FilePath => non_empty(&scope.file_path),
        Computed::FileRelativePath => non_empty(&scope.relative_path),
        Computed::Complete => None,
        Computed::Descendants(base, concrete) => scope.descendants.iter().find(|(b, c, _)| b == base && *c == concrete).and_then(|(_, _, l)| l.first().cloned()),
        Computed::ParameterTypes => Some(format!("[{}]", scope.parameters.iter().map(|(_, t)| t.as_str()).collect::<Vec<_>>().join(", "))),
        Computed::IterableVariable => scope.nearest().find_map(|(n, t)| {
            if Kind::Iterable.matches(t) {
                Some(n.clone())
            } else {
                Kind::Map.matches(t).then(|| format!("{n}.keySet()"))
            }
        }),
        Computed::CastToLeftSide => None,
        Computed::Annotated(annotation) => scope.annotated.iter().find(|(a, _)| a == annotation).and_then(|(_, l)| l.first().cloned()),
        Computed::AnonymousSuper => non_empty(scope.expected.trim().trim_end_matches('?')),
        Computed::Case(case, var) => non_empty(&recase(case, value_of(var)?)),
        Computed::Script(text) => non_empty(&evaluate(&parse_node(text)?, scope, values)?),
    }
}

/// A composing expression: a quoted text, a variable, or a call.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Node {
    Text(String),
    Var(String),
    Call(String, Vec<Node>),
}

impl Node {
    /// As IntelliJ writes it, for [`parse_simple`].
    fn written(&self) -> String {
        match self {
            Node::Text(t) => format!("\"{t}\""),
            Node::Var(v) => v.clone(),
            Node::Call(f, args) => format!("{f}({})", args.iter().map(Node::written).collect::<Vec<_>>().join(", ")),
        }
    }
}

/// The whole of `text` as one expression; strings take Java's escapes.
fn parse_node(text: &str) -> Option<Node> {
    fn node(chars: &[char], i: &mut usize) -> Option<Node> {
        let skip = |i: &mut usize| {
            while chars.get(*i).is_some_and(|c| c.is_whitespace()) {
                *i += 1;
            }
        };
        skip(i);
        if chars.get(*i) == Some(&'"') {
            *i += 1;
            let mut out = String::new();
            loop {
                match chars.get(*i)? {
                    '"' => break,
                    '\\' => {
                        *i += 1;
                        out.push(match chars.get(*i)? {
                            'n' => '\n',
                            't' => '\t',
                            c => *c,
                        });
                    }
                    c => out.push(*c),
                }
                *i += 1;
            }
            *i += 1;
            return Some(Node::Text(out));
        }
        let start = *i;
        while chars.get(*i).is_some_and(|c| c.is_alphanumeric() || *c == '_') {
            *i += 1;
        }
        if start == *i || chars[start].is_ascii_digit() {
            return None;
        }
        let name: String = chars[start..*i].iter().collect();
        skip(i);
        if chars.get(*i) != Some(&'(') {
            return Some(Node::Var(name));
        }
        *i += 1;
        let mut args = Vec::new();
        skip(i);
        if chars.get(*i) == Some(&')') {
            *i += 1;
            return Some(Node::Call(name, args));
        }
        loop {
            args.push(node(chars, i)?);
            skip(i);
            match chars.get(*i)? {
                ',' => *i += 1,
                ')' => {
                    *i += 1;
                    return Some(Node::Call(name, args));
                }
                _ => return None,
            }
        }
    }
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    let out = node(&chars, &mut i)?;
    chars[i..].iter().all(|c| c.is_whitespace()).then_some(out)
}

/// The text functions a composing expression adds, by name and number of
/// arguments (`None`: any).
fn script_function(name: &str) -> Option<Option<usize>> {
    Some(match name {
        "concat" => None,
        "substringBefore" => Some(2),
        "regularExpression" => Some(3),
        "firstWord" | "spacesToUnderscores" | "underscoresToSpaces" | "underscoresToCamelCase" | "escapeString" => Some(1),
        "lineCommentStart" | "commentStart" | "commentEnd" | "blockCommentStart" | "blockCommentEnd" | "qualifiedClassName" | "expectedType" => Some(0),
        n if case_function(n).is_some() => Some(1),
        _ => return None,
    })
}

fn case_function(name: &str) -> Option<Case> {
    Some(match name {
        "camelCase" => Case::Camel,
        "capitalize" => Case::Capitalize,
        "decapitalize" => Case::Decapitalize,
        "snakeCase" => Case::Snake,
        "lowercaseAndDash" => Case::LowerDash,
        "capitalizeAndUnderscore" => Case::UpperUnderscore,
        "spaceSeparated" => Case::Spaced,
        "lowercase" => Case::Lower,
        "uppercase" => Case::Upper,
        _ => return None,
    })
}

/// Whether the editor works out every part of `node`.
fn supported(node: &Node) -> bool {
    match node {
        Node::Text(_) | Node::Var(_) => true,
        Node::Call(f, args) => match script_function(f) {
            Some(arity) => arity.is_none_or(|n| n == args.len()) && args.iter().all(supported),
            None => matches!(parse_simple(&node.written()), Some(Expression::Computed(c)) if !matches!(c, Computed::Script(_))),
        },
    }
}

/// What a composing expression works out to, as IntelliJ's macros do:
/// `concat` joins what its parts give, `substringBefore(s, d)` is what's
/// before the first `d` (empty when `s` starts with it or has none),
/// `regularExpression(s, pattern, replacement)` replaces every match.
fn evaluate(node: &Node, scope: &Scope, values: &[(String, String)]) -> Option<String> {
    let arg = |i: usize| match node {
        Node::Call(_, args) => evaluate(args.get(i)?, scope, values),
        _ => None,
    };
    let (name, args) = match node {
        Node::Text(t) => return Some(t.clone()),
        Node::Var(v) => return values.iter().find(|(n, _)| n == v).map(|(_, v)| v.clone()),
        Node::Call(name, args) => (name.as_str(), args),
    };
    if let Some(case) = case_function(name) {
        return Some(recase(case, &arg(0)?));
    }
    Some(match name {
        "concat" => {
            let joined: String = (0..args.len()).filter_map(arg).collect();
            return (!joined.is_empty()).then_some(joined);
        }
        "substringBefore" => {
            let (text, delimiter) = (arg(0)?, arg(1)?);
            match text.find(&delimiter) {
                Some(at) if at > 0 => text[..at].to_owned(),
                _ => String::new(),
            }
        }
        "regularExpression" => {
            let pattern = regex::Regex::new(&arg(1)?).ok()?;
            pattern.replace_all(&arg(0)?, arg(2)?.as_str()).into_owned()
        }
        "firstWord" => {
            let text = arg(0)?;
            text.split(' ').next().unwrap_or_default().to_owned()
        }
        "spacesToUnderscores" => arg(0)?.replace(' ', "_"),
        "underscoresToSpaces" => arg(0)?.replace('_', " "),
        "underscoresToCamelCase" => {
            let text = arg(0)?;
            let mut words = text.split('_');
            let first = words.next().unwrap_or_default().to_lowercase();
            first + &words.filter(|w| w.starts_with(char::is_alphanumeric)).map(|w| recase(Case::Capitalize, &w.to_lowercase())).collect::<String>()
        }
        "escapeString" => arg(0)?,
        // Kotlin and Java comment with `//` and `/* */`.
        "lineCommentStart" | "commentStart" => "//".to_owned(),
        "commentEnd" => String::new(),
        "blockCommentStart" => "/*".to_owned(),
        "blockCommentEnd" => "*/".to_owned(),
        "qualifiedClassName" if scope.class_name.is_empty() => return None,
        "qualifiedClassName" if scope.package.is_empty() => scope.class_name.clone(),
        "qualifiedClassName" => format!("{}.{}", scope.package, scope.class_name),
        "expectedType" => (!scope.expected.trim().is_empty()).then(|| scope.expected.trim().to_owned())?,
        _ => match parse_simple(&node.written())? {
            Expression::Computed(Computed::Script(_)) => return None,
            Expression::Computed(c) => compute(c, scope, values)?,
            Expression::Copy(v) => values.iter().find(|(n, _)| *n == v).map(|(_, v)| v.clone())?,
            Expression::Text(t) => t,
            Expression::Choices(c) => c.first()?.clone(),
        },
    })
}

/// IntelliJ's first name for a variable of a type: `s` for a String, `o`
/// for an Object, a primitive's first letter, else the class's name in
/// lower camel case (`Map.Entry<K, V>` → `entry`, `Item[]` → `items`).
fn name_for_type(ty: &str) -> Option<String> {
    let ty = ty.trim().trim_end_matches('?');
    let array = ty.ends_with("[]");
    let base = ty.trim_end_matches("[]").split('<').next().unwrap_or(ty).trim();
    let base = base.rsplit('.').next().unwrap_or(base);
    let camel = |b: &str| {
        let mut c = b.chars();
        c.next().map(|first| first.to_lowercase().chain(c).collect::<String>())
    };
    if array {
        return camel(base).map(|n| format!("{n}s"));
    }
    let name = match base {
        "" => return None,
        "String" => "s".to_owned(),
        "Object" | "Any" => "o".to_owned(),
        "int" | "long" | "short" | "byte" | "char" | "boolean" | "float" | "double" => base[..1].to_owned(),
        _ => camel(base)?,
    };
    Some(name)
}


#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Template {
    pub name: Text,
    pub description: Text,
    pub value: Text,
    pub vars: Cow<'static, [Var]>,
    pub contexts: Cow<'static, [Context]>,
}

const KOTLIN: &[Template] = &[
    Template { name: s("main"), description: s("main() function"), value: s("fun main($ARGS$) {\n  $END$\n}"), vars: Cow::Borrowed(&[Var { name: s("ARGS"), default: s(""), stop: false, copy_of: None, computed: None, skip: false }]), contexts: Cow::Borrowed(&[Context::TopLevel]) },
    Template { name: s("maina"), description: s("main(args) function"), value: s("fun main(args: Array<String>) {\n  $END$\n}"), vars: Cow::Borrowed(&[]), contexts: Cow::Borrowed(&[Context::TopLevel]) },
    Template { name: s("maino"), description: s("main(args) function"), value: s("@JvmStatic\nfun main(args: Array<String>) {\n  $END$\n}"), vars: Cow::Borrowed(&[]), contexts: Cow::Borrowed(&[Context::Object]) },
    Template { name: s("sout"), description: s("Prints a string to System.out"), value: s("println($END$)"), vars: Cow::Borrowed(&[]), contexts: Cow::Borrowed(&[Context::Statement]) },
    Template { name: s("serr"), description: s("Prints a string to System.err"), value: s("System.err.println($END$)"), vars: Cow::Borrowed(&[]), contexts: Cow::Borrowed(&[Context::Statement]) },
    Template { name: s("soutv"), description: s("Prints a value to System.out"), value: s("println(\"$EXPR_COPY$ = $DOLLAR${$EXPR$}\")"), vars: Cow::Borrowed(&[Var { name: s("DOLLAR"), default: s("$"), stop: false, copy_of: None, computed: None, skip: false }, Var { name: s("EXPR"), default: s("expr"), stop: true, copy_of: None, computed: None, skip: false }, Var { name: s("EXPR_COPY"), default: s(""), stop: false, copy_of: Some(s("EXPR")), computed: None, skip: false }]), contexts: Cow::Borrowed(&[Context::Statement]) },
    Template { name: s("iter"), description: s("Iterate over elements of iterable (for-in loop)"), value: s("for ($VAR$ in $ITERABLE$) {\n$END$\n}"), vars: Cow::Borrowed(&[Var { name: s("ITERABLE"), default: s("iterable"), stop: true, copy_of: None, computed: Some(Computed::VariableOf(Kind::Iterable)), skip: false }, Var { name: s("VAR"), default: s("i"), stop: true, copy_of: None, computed: None, skip: false }]), contexts: Cow::Borrowed(&[Context::Statement]) },
    Template { name: s("ifn"), description: s("Inserts 'if null' expression"), value: s("if ($VAR$ == null) {\n$END$\n}"), vars: Cow::Borrowed(&[Var { name: s("VAR"), default: s("i"), stop: true, copy_of: None, computed: Some(Computed::VariableOf(Kind::Any)), skip: false }]), contexts: Cow::Borrowed(&[Context::Expression]) },
    Template { name: s("inn"), description: s("Inserts 'if not null' expression"), value: s("if ($VAR$ != null) {\n$END$\n}"), vars: Cow::Borrowed(&[Var { name: s("VAR"), default: s("i"), stop: true, copy_of: None, computed: Some(Computed::VariableOf(Kind::Any)), skip: false }]), contexts: Cow::Borrowed(&[Context::Expression]) },
    Template { name: s("void"), description: s("Function returning nothing"), value: s("fun $NAME$($PARAMS$) {\n$END$\n}"), vars: Cow::Borrowed(&[Var { name: s("NAME"), default: s(""), stop: true, copy_of: None, computed: None, skip: false }, Var { name: s("PARAMS"), default: s(""), stop: true, copy_of: None, computed: None, skip: false }]), contexts: Cow::Borrowed(&[Context::Class, Context::Statement, Context::TopLevel]) },
    Template { name: s("fun0"), description: s("Function with no parameters"), value: s("fun $NAME$() : $RETURN$ {\n$END$\n}"), vars: Cow::Borrowed(&[Var { name: s("NAME"), default: s(""), stop: true, copy_of: None, computed: None, skip: false }, Var { name: s("RETURN"), default: s("Unit"), stop: true, copy_of: None, computed: None, skip: false }]), contexts: Cow::Borrowed(&[Context::Class, Context::Statement, Context::TopLevel]) },
    Template { name: s("fun1"), description: s("Function with one parameter"), value: s("fun $NAME$($PARAM1$ : $PARAM1TYPE$) : $RETURN$ {\n$END$\n}"), vars: Cow::Borrowed(&[Var { name: s("NAME"), default: s(""), stop: true, copy_of: None, computed: None, skip: false }, Var { name: s("PARAM1"), default: s("x"), stop: true, copy_of: None, computed: None, skip: false }, Var { name: s("PARAM1TYPE"), default: s("Any"), stop: true, copy_of: None, computed: None, skip: false }, Var { name: s("RETURN"), default: s("Unit"), stop: true, copy_of: None, computed: None, skip: false }]), contexts: Cow::Borrowed(&[Context::Class, Context::Statement, Context::TopLevel]) },
    Template { name: s("fun2"), description: s("Function with two parameters"), value: s("fun $NAME$($PARAM1$ : $PARAM1TYPE$, $PARAM2$ : $PARAM2TYPE$) : $RETURN$ {\n$END$\n}"), vars: Cow::Borrowed(&[Var { name: s("NAME"), default: s(""), stop: true, copy_of: None, computed: None, skip: false }, Var { name: s("PARAM1"), default: s("x"), stop: true, copy_of: None, computed: None, skip: false }, Var { name: s("PARAM1TYPE"), default: s("Any"), stop: true, copy_of: None, computed: None, skip: false }, Var { name: s("PARAM2"), default: s("y"), stop: true, copy_of: None, computed: None, skip: false }, Var { name: s("PARAM2TYPE"), default: s("Any"), stop: true, copy_of: None, computed: None, skip: false }, Var { name: s("RETURN"), default: s("Unit"), stop: true, copy_of: None, computed: None, skip: false }]), contexts: Cow::Borrowed(&[Context::Class, Context::Statement, Context::TopLevel]) },
    Template { name: s("interface"), description: s("Interface"), value: s("interface $NAME$ {\n$END$\n}"), vars: Cow::Borrowed(&[Var { name: s("NAME"), default: s(""), stop: true, copy_of: None, computed: None, skip: false }]), contexts: Cow::Borrowed(&[Context::Class, Context::Statement, Context::TopLevel]) },
    Template { name: s("singleton"), description: s("Singleton"), value: s("object $NAME$ {\n$END$\n}"), vars: Cow::Borrowed(&[Var { name: s("NAME"), default: s(""), stop: true, copy_of: None, computed: None, skip: false }]), contexts: Cow::Borrowed(&[Context::Class, Context::Statement, Context::TopLevel]) },
    Template { name: s("closure"), description: s("Closure (function without name)"), value: s("{$PARAM$ -> $PARAM_COPY$}"), vars: Cow::Borrowed(&[Var { name: s("PARAM"), default: s("x"), stop: true, copy_of: None, computed: None, skip: false }, Var { name: s("PARAM_COPY"), default: s(""), stop: false, copy_of: Some(s("PARAM")), computed: None, skip: false }]), contexts: Cow::Borrowed(&[Context::Expression, Context::Statement]) },
    Template { name: s("anonymous"), description: s("Anonymous class"), value: s("object : $SUPERTYPE$ {\n$END$\n}"), vars: Cow::Borrowed(&[Var { name: s("SUPERTYPE"), default: s("Object"), stop: true, copy_of: None, computed: Some(Computed::AnonymousSuper), skip: false }]), contexts: Cow::Borrowed(&[Context::Expression, Context::Statement]) },
    Template { name: s("exfun"), description: s("Extension function"), value: s("fun $RECEIVER$.$NAME$($PARAMS$) : $RETURN$ {\n$END$\n}"), vars: Cow::Borrowed(&[Var { name: s("RECEIVER"), default: s("Any"), stop: true, copy_of: None, computed: None, skip: false }, Var { name: s("NAME"), default: s("f"), stop: true, copy_of: None, computed: None, skip: false }, Var { name: s("PARAMS"), default: s(""), stop: true, copy_of: None, computed: None, skip: false }, Var { name: s("RETURN"), default: s("Unit"), stop: true, copy_of: None, computed: None, skip: false }]), contexts: Cow::Borrowed(&[Context::Class, Context::TopLevel]) },
    Template { name: s("exval"), description: s("Extension read-only property"), value: s("val $RECEIVER$.$NAME$ : $TYPE$\nget() {\n$END$\n}"), vars: Cow::Borrowed(&[Var { name: s("RECEIVER"), default: s("Any"), stop: true, copy_of: None, computed: None, skip: false }, Var { name: s("NAME"), default: s("v"), stop: true, copy_of: None, computed: None, skip: false }, Var { name: s("TYPE"), default: s("Any"), stop: true, copy_of: None, computed: None, skip: false }]), contexts: Cow::Borrowed(&[Context::Class, Context::TopLevel]) },
    Template { name: s("exvar"), description: s("Extension read-write property"), value: s("var $RECEIVER$.$NAME$ : $TYPE$\nget() {\n$END$\n}\nset(value) {\n \n}"), vars: Cow::Borrowed(&[Var { name: s("RECEIVER"), default: s("Any"), stop: true, copy_of: None, computed: None, skip: false }, Var { name: s("NAME"), default: s("v"), stop: true, copy_of: None, computed: None, skip: false }, Var { name: s("TYPE"), default: s("Any"), stop: true, copy_of: None, computed: None, skip: false }]), contexts: Cow::Borrowed(&[Context::Class, Context::TopLevel]) },
    Template { name: s("psvm"), description: s("main() function"), value: s("fun main($ARGS$) {\n  $END$\n}"), vars: Cow::Borrowed(&[Var { name: s("ARGS"), default: s(""), stop: false, copy_of: None, computed: None, skip: false }]), contexts: Cow::Borrowed(&[Context::TopLevel]) },
    Template { name: s("psvma"), description: s("main(args) function"), value: s("fun main(args: Array<String>) {\n  $END$\n}"), vars: Cow::Borrowed(&[]), contexts: Cow::Borrowed(&[Context::TopLevel]) },
    Template { name: s("psvmo"), description: s("main(args) function"), value: s("@JvmStatic\nfun main(args: Array<String>) {\n  $END$\n}"), vars: Cow::Borrowed(&[]), contexts: Cow::Borrowed(&[Context::Object]) },
    Template { name: s("object"), description: s("Anonymous class"), value: s("object : $SUPERTYPE$ {\n$END$\n}"), vars: Cow::Borrowed(&[Var { name: s("SUPERTYPE"), default: s("Object"), stop: true, copy_of: None, computed: None, skip: false }]), contexts: Cow::Borrowed(&[Context::Expression, Context::Statement]) },
    Template { name: s("soutf"), description: s("Prints current class and function name to System.out"), value: s("println(\"$CLASS_NAME$.$FUNCTION_NAME$\")"), vars: Cow::Borrowed(&[Var { name: s("CLASS_NAME"), default: s(""), stop: false, copy_of: None, computed: Some(Computed::ClassName), skip: false }, Var { name: s("FUNCTION_NAME"), default: s(""), stop: false, copy_of: None, computed: Some(Computed::MethodName), skip: false }]), contexts: Cow::Borrowed(&[Context::Statement]) },
    Template { name: s("soutp"), description: s("Prints function parameter names and values to System.out"), value: s("println(\"$FORMAT$\")"), vars: Cow::Borrowed(&[Var { name: s("FORMAT"), default: s(""), stop: false, copy_of: None, computed: Some(Computed::KotlinParameters), skip: false }]), contexts: Cow::Borrowed(&[Context::Statement]) },
];
const JAVA: &[Template] = &[
    Template { name: s("sout"), description: s("Prints a string to System.out"), value: s("System.out.println($END$);"), vars: Cow::Borrowed(&[]), contexts: Cow::Borrowed(&[Context::Statement]) },
    Template { name: s("serr"), description: s("Prints a string to System.err"), value: s("System.err.println($END$);"), vars: Cow::Borrowed(&[]), contexts: Cow::Borrowed(&[Context::Statement]) },
    Template { name: s("souf"), description: s("Prints a formatted string to System.out"), value: s("System.out.printf(\"$END$\");"), vars: Cow::Borrowed(&[]), contexts: Cow::Borrowed(&[Context::Statement]) },
    Template { name: s("soutv"), description: s("Prints a value to System.out"), value: s("System.out.println(\"$EXPR_COPY$ = \" + $EXPR$);"), vars: Cow::Borrowed(&[Var { name: s("EXPR"), default: s("expr"), stop: true, copy_of: None, computed: None, skip: false }, Var { name: s("EXPR_COPY"), default: s(""), stop: false, copy_of: Some(s("EXPR")), computed: None, skip: false }]), contexts: Cow::Borrowed(&[Context::Statement]) },
    Template { name: s("psvm"), description: s("main() method declaration"), value: s("public static void main(String[] args){\n  $END$\n}"), vars: Cow::Borrowed(&[]), contexts: Cow::Borrowed(&[Context::Class]) },
    Template { name: s("fori"), description: s("Create iteration loop"), value: s("for(int $INDEX$ = 0; $INDEX$ < $LIMIT$; $INDEX$++) {\n  $END$\n}"), vars: Cow::Borrowed(&[Var { name: s("INDEX"), default: s("i"), stop: true, copy_of: None, computed: Some(Computed::IndexName), skip: false }, Var { name: s("LIMIT"), default: s(""), stop: true, copy_of: None, computed: None, skip: false }]), contexts: Cow::Borrowed(&[Context::Statement]) },
    Template { name: s("itar"), description: s("Iterate elements of array"), value: s("for(int $INDEX$ = 0; $INDEX$ < $ARRAY$.length; $INDEX$++) {\n  $ELEMENT_TYPE$ $VAR$ = $ARRAY$[$INDEX$];\n  $END$\n}"), vars: Cow::Borrowed(&[Var { name: s("INDEX"), default: s("i"), stop: true, copy_of: None, computed: Some(Computed::IndexName), skip: false }, Var { name: s("ARRAY"), default: s("array"), stop: true, copy_of: None, computed: Some(Computed::VariableOf(Kind::Array)), skip: false }, Var { name: s("ELEMENT_TYPE"), default: s("Object"), stop: true, copy_of: None, computed: Some(Computed::ElementOf("ARRAY")), skip: false }, Var { name: s("VAR"), default: s("o"), stop: true, copy_of: None, computed: None, skip: false }]), contexts: Cow::Borrowed(&[Context::Statement]) },
    Template { name: s("iter"), description: s("Iterate Iterable or array"), value: s("for ($ELEMENT_TYPE$ $VAR$ : $ITERABLE_TYPE$) {\n  $END$\n}"), vars: Cow::Borrowed(&[Var { name: s("ITERABLE_TYPE"), default: s("iterable"), stop: true, copy_of: None, computed: Some(Computed::VariableOf(Kind::Iterable)), skip: false }, Var { name: s("ELEMENT_TYPE"), default: s("Object"), stop: true, copy_of: None, computed: Some(Computed::ElementOf("ITERABLE_TYPE")), skip: false }, Var { name: s("VAR"), default: s("o"), stop: true, copy_of: None, computed: None, skip: false }]), contexts: Cow::Borrowed(&[Context::Statement]) },
    Template { name: s("ifn"), description: s("Inserts 'if null' statement"), value: s("if ($VAR$ == null) {\n$END$\n}"), vars: Cow::Borrowed(&[Var { name: s("VAR"), default: s("var"), stop: true, copy_of: None, computed: Some(Computed::VariableOf(Kind::Any)), skip: false }]), contexts: Cow::Borrowed(&[Context::Statement]) },
    Template { name: s("inn"), description: s("Inserts 'if not null' statement"), value: s("if ($VAR$ != null) {\n$END$\n}"), vars: Cow::Borrowed(&[Var { name: s("VAR"), default: s("var"), stop: true, copy_of: None, computed: Some(Computed::VariableOf(Kind::Any)), skip: false }]), contexts: Cow::Borrowed(&[Context::Statement]) },
    Template { name: s("St"), description: s("String"), value: s("String "), vars: Cow::Borrowed(&[]), contexts: Cow::Borrowed(&[Context::Class, Context::Statement]) },
    Template { name: s("psf"), description: s("public static final"), value: s("public static final "), vars: Cow::Borrowed(&[]), contexts: Cow::Borrowed(&[Context::Class]) },
    Template { name: s("prsf"), description: s("private static final"), value: s("private static final "), vars: Cow::Borrowed(&[]), contexts: Cow::Borrowed(&[Context::Class]) },
    Template { name: s("psfi"), description: s("public static final int"), value: s("public static final int "), vars: Cow::Borrowed(&[]), contexts: Cow::Borrowed(&[Context::Class]) },
    Template { name: s("psfs"), description: s("public static final String"), value: s("public static final String "), vars: Cow::Borrowed(&[]), contexts: Cow::Borrowed(&[Context::Class]) },
    Template { name: s("thr"), description: s("throw new"), value: s("throw new "), vars: Cow::Borrowed(&[]), contexts: Cow::Borrowed(&[Context::Statement]) },
    Template { name: s("else-if"), description: s("Add else-if branch"), value: s("else if($CONDITION$){\n$END$\n} "), vars: Cow::Borrowed(&[Var { name: s("CONDITION"), default: s(""), stop: true, copy_of: None, computed: None, skip: false }]), contexts: Cow::Borrowed(&[Context::Else]) },
    Template { name: s("C"), description: s("Surround with Callable"), value: s("java.util.concurrent.Callable<$RET$> callable = new java.util.concurrent.Callable<$RET$>() {\n  public $RET$ call() throws Exception {\n    $SELECTION$\n    $END$ \n  }\n};"), vars: Cow::Borrowed(&[Var { name: s("RET"), default: s("java.lang.Object"), stop: true, copy_of: None, computed: None, skip: false }]), contexts: Cow::Borrowed(&[Context::Statement]) },
    Template { name: s("RL"), description: s("Surround with ReadWriteLock.readLock"), value: s("$LOCK$.readLock().lock();\ntry { \n  $SELECTION$\n} finally {\n  $LOCK$.readLock().unlock();\n}\n"), vars: Cow::Borrowed(&[Var { name: s("LOCK"), default: s(""), stop: true, copy_of: None, computed: None, skip: false }]), contexts: Cow::Borrowed(&[Context::Statement]) },
    Template { name: s("WL"), description: s("Surround with ReadWriteLock.writeLock"), value: s("$LOCK$.writeLock().lock();\ntry { \n  $SELECTION$\n} finally {\n  $LOCK$.writeLock().unlock();\n}\n"), vars: Cow::Borrowed(&[Var { name: s("LOCK"), default: s(""), stop: true, copy_of: None, computed: None, skip: false }]), contexts: Cow::Borrowed(&[Context::Statement]) },
    Template { name: s("I"), description: s("Iterate Iterable or array"), value: s("for ($ELEMENT_TYPE$ $VAR$ : $SELECTION$) {\n  $END$\n}\n"), vars: Cow::Borrowed(&[Var { name: s("ELEMENT_TYPE"), default: s("java.lang.Object"), stop: false, copy_of: None, computed: None, skip: false }, Var { name: s("VAR"), default: s(""), stop: true, copy_of: None, computed: None, skip: false }]), contexts: Cow::Borrowed(&[Context::Statement]) },
    Template { name: s("soutm"), description: s("Prints current class and method names to System.out"), value: s("System.out.println(\"$CLASS_NAME$.$METHOD_NAME$\");"), vars: Cow::Borrowed(&[Var { name: s("CLASS_NAME"), default: s(""), stop: false, copy_of: None, computed: Some(Computed::ClassName), skip: false }, Var { name: s("METHOD_NAME"), default: s(""), stop: false, copy_of: None, computed: Some(Computed::MethodName), skip: false }]), contexts: Cow::Borrowed(&[Context::Statement]) },
    Template { name: s("soutp"), description: s("Prints method parameter names and values to System.out"), value: s("System.out.println($FORMAT$);"), vars: Cow::Borrowed(&[Var { name: s("FORMAT"), default: s(""), stop: false, copy_of: None, computed: Some(Computed::ParameterInfo), skip: false }]), contexts: Cow::Borrowed(&[Context::Statement]) },
    Template { name: s("ritar"), description: s("Iterate elements of array in reverse order"), value: s("for(int $INDEX$ = $ARRAY$.length - 1; $INDEX$ >= 0; $INDEX$--) {\n  $ELEMENT_TYPE$ $VAR$ = $ARRAY$[$INDEX$];\n  $END$\n}"), vars: Cow::Borrowed(&[Var { name: s("INDEX"), default: s("i"), stop: true, copy_of: None, computed: Some(Computed::IndexName), skip: false }, Var { name: s("ARRAY"), default: s("array"), stop: true, copy_of: None, computed: Some(Computed::VariableOf(Kind::Array)), skip: false }, Var { name: s("ELEMENT_TYPE"), default: s("Object"), stop: false, copy_of: None, computed: Some(Computed::ElementOf("ARRAY")), skip: false }, Var { name: s("VAR"), default: s("o"), stop: true, copy_of: None, computed: None, skip: false }]), contexts: Cow::Borrowed(&[Context::Statement]) },
    Template { name: s("itli"), description: s("Iterate elements of java.util.List"), value: s("for (int $INDEX$ = 0; $INDEX$ < $LIST$.size(); $INDEX$++) {\n  $ELEMENT_TYPE$ $VAR$ = $LIST$.get($INDEX$);\n  $END$\n}"), vars: Cow::Borrowed(&[Var { name: s("INDEX"), default: s("i"), stop: true, copy_of: None, computed: Some(Computed::IndexName), skip: false }, Var { name: s("LIST"), default: s("list"), stop: true, copy_of: None, computed: Some(Computed::VariableOf(Kind::List)), skip: false }, Var { name: s("ELEMENT_TYPE"), default: s("Object"), stop: true, copy_of: None, computed: Some(Computed::ElementOf("LIST")), skip: false }, Var { name: s("VAR"), default: s("o"), stop: true, copy_of: None, computed: None, skip: false }]), contexts: Cow::Borrowed(&[Context::Statement]) },
    Template { name: s("itm"), description: s("Iterate entries of a map"), value: s("for (java.util.Map.Entry<$KEY_TYPE$, $VALUE_TYPE$> $ENTRY$: $MAP$.entrySet()) {\n  $KEY_TYPE$ $KEY$ = $ENTRY$.getKey();\n  $VALUE_TYPE$ $VALUE$ = $ENTRY$.getValue();\n  $END$\n}"), vars: Cow::Borrowed(&[Var { name: s("MAP"), default: s("map"), stop: true, copy_of: None, computed: Some(Computed::VariableOf(Kind::Map)), skip: false }, Var { name: s("KEY_TYPE"), default: s("Object"), stop: false, copy_of: None, computed: Some(Computed::TypeArgument("MAP", 0)), skip: false }, Var { name: s("VALUE_TYPE"), default: s("Object"), stop: false, copy_of: None, computed: Some(Computed::TypeArgument("MAP", 1)), skip: false }, Var { name: s("ENTRY"), default: s("entry"), stop: true, copy_of: None, computed: None, skip: false }, Var { name: s("KEY"), default: s("key"), stop: true, copy_of: None, computed: None, skip: false }, Var { name: s("VALUE"), default: s("value"), stop: true, copy_of: None, computed: None, skip: false }]), contexts: Cow::Borrowed(&[Context::Statement]) },
    Template { name: s("lst"), description: s("Get the last element of an array"), value: s("$ARRAY$[$ARRAY$.length - 1]"), vars: Cow::Borrowed(&[Var { name: s("ARRAY"), default: s("array"), stop: true, copy_of: None, computed: Some(Computed::VariableOf(Kind::Array)), skip: false }]), contexts: Cow::Borrowed(&[Context::Expression]) },
    Template { name: s("mn"), description: s("Set lesser value to a variable"), value: s("$VAR$ = Math.min($VAR$, $END$);"), vars: Cow::Borrowed(&[Var { name: s("VAR"), default: s(""), stop: true, copy_of: None, computed: Some(Computed::VariableOf(Kind::Number)), skip: false }]), contexts: Cow::Borrowed(&[Context::Statement]) },
    Template { name: s("mx"), description: s("Set greater value to a variable"), value: s("$VAR$ = Math.max($VAR$, $END$);"), vars: Cow::Borrowed(&[Var { name: s("VAR"), default: s(""), stop: true, copy_of: None, computed: Some(Computed::VariableOf(Kind::Number)), skip: false }]), contexts: Cow::Borrowed(&[Context::Statement]) },
    Template { name: s("inst"), description: s("Checks object type with instanceof and down-casts it"), value: s("if ($EXPR$ instanceof $TYPE$) {\n  $TYPE$ $VAR$ = ($TYPE$)$EXPR$;\n  $END$\n}"), vars: Cow::Borrowed(&[Var { name: s("EXPR"), default: s("expr"), stop: true, copy_of: None, computed: Some(Computed::VariableOf(Kind::Object)), skip: false }, Var { name: s("TYPE"), default: s(""), stop: true, copy_of: None, computed: Some(Computed::TypeOf("EXPR")), skip: false }, Var { name: s("VAR"), default: s(""), stop: true, copy_of: None, computed: Some(Computed::NameFor("TYPE")), skip: false }]), contexts: Cow::Borrowed(&[Context::Statement]) },
    Template { name: s("lazy"), description: s("Performs lazy initialization"), value: s("if ($VAR$ == null) {\n  $VAR$ = new $TYPE$($END$);\n}"), vars: Cow::Borrowed(&[Var { name: s("VAR"), default: s(""), stop: true, copy_of: None, computed: Some(Computed::VariableOf(Kind::Object)), skip: false }, Var { name: s("TYPE"), default: s(""), stop: true, copy_of: None, computed: Some(Computed::TypeOf("VAR")), skip: false }]), contexts: Cow::Borrowed(&[Context::Statement]) },
    Template { name: s("toar"), description: s("Stores elements of java.util.Collection into array"), value: s("$COLLECTION$.toArray(new $COMPONENT_TYPE$[0])$END$"), vars: Cow::Borrowed(&[Var { name: s("COMPONENT_TYPE"), default: s("Object"), stop: true, copy_of: None, computed: Some(Computed::ExpectedElement), skip: false }, Var { name: s("COLLECTION"), default: s("collection"), stop: true, copy_of: None, computed: Some(Computed::VariableOf(Kind::Collection)), skip: false }]), contexts: Cow::Borrowed(&[Context::Expression]) },
    Template { name: s("itco"), description: s("Iterate elements of java.util.Collection"), value: s("for($ITER_TYPE$ $ITER$ = $COLLECTION$.iterator(); $ITER$.hasNext(); ) {\n  $ELEMENT_TYPE$ $VAR$ =$CAST$ $ITER$.next();\n  $END$\n}"), vars: Cow::Borrowed(&[Var { name: s("ITER"), default: s("iterator"), stop: true, copy_of: None, computed: Some(Computed::NameFor("ITER_TYPE")), skip: false }, Var { name: s("COLLECTION"), default: s("collection"), stop: true, copy_of: None, computed: Some(Computed::VariableOf(Kind::Collection)), skip: false }, Var { name: s("ELEMENT_TYPE"), default: s("Object"), stop: true, copy_of: None, computed: Some(Computed::ElementOf("COLLECTION")), skip: false }, Var { name: s("VAR"), default: s("o"), stop: true, copy_of: None, computed: Some(Computed::NameFor("ELEMENT_TYPE")), skip: false }, Var { name: s("ITER_TYPE"), default: s("java.util.Iterator"), stop: false, copy_of: None, computed: Some(Computed::IteratorOf("COLLECTION")), skip: false }, Var { name: s("CAST"), default: s(""), stop: false, copy_of: None, computed: Some(Computed::CastToLeftSide), skip: false }]), contexts: Cow::Borrowed(&[Context::Statement]) },
    Template { name: s("geti"), description: s("Inserts singleton method getInstance"), value: s("public static $CLASS_NAME$ getInstance() {\n  return $VALUE$;\n}"), vars: Cow::Borrowed(&[Var { name: s("CLASS_NAME"), default: s(""), stop: false, copy_of: None, computed: Some(Computed::ClassName), skip: false }, Var { name: s("VALUE"), default: s("null"), stop: true, copy_of: None, computed: None, skip: false }]), contexts: Cow::Borrowed(&[Context::Class]) },
];

/// The built-in templates of a language: `kotlin` or Java.
pub fn builtin(kotlin: bool) -> &'static [Template] {
    if kotlin { KOTLIN } else { JAVA }
}

const fn var(name: &'static str, default: &'static str, stop: bool) -> Var {
    Var { name: s(name), default: s(default), stop, copy_of: None, computed: None, skip: false }
}

const COMPOSE_CODE: &[Context] = &[Context::Statement, Context::Expression, Context::Class, Context::TopLevel, Context::Object];

/// Android Studio's "AndroidCompose" group (compose-ide-plugin's
/// AndroidCompose.xml): offered in Kotlin files of Compose modules.
const COMPOSE: &[Template] = &[
    Template { name: s("W"), description: s("Surround with widget"), value: s("$WIDGET$ {\n$SELECTION$$END$\n}"), vars: Cow::Borrowed(&[var("WIDGET", "androidx.compose.foundation.layout.Box", true)]), contexts: Cow::Borrowed(COMPOSE_CODE) },
    Template { name: s("WR"), description: s("Surround with Row"), value: s("$WIDGET$ {\n$SELECTION$$END$\n}"), vars: Cow::Borrowed(&[var("WIDGET", "androidx.compose.foundation.layout.Row", false)]), contexts: Cow::Borrowed(COMPOSE_CODE) },
    Template { name: s("WC"), description: s("Surround with Column"), value: s("$WIDGET$ {\n$SELECTION$$END$\n}"), vars: Cow::Borrowed(&[var("WIDGET", "androidx.compose.foundation.layout.Column", false)]), contexts: Cow::Borrowed(COMPOSE_CODE) },
    Template { name: s("comp"), description: s("Create @Composable function"), value: s("@androidx.compose.runtime.Composable\nfun $NAME$(modifier: androidx.compose.ui.Modifier = androidx.compose.ui.Modifier) {\n$END$\n}"), vars: Cow::Borrowed(&[var("NAME", "", true)]), contexts: Cow::Borrowed(COMPOSE_CODE) },
    Template { name: s("paddp"), description: s("Add padding Modifier in dp"), value: s("androidx.compose.ui.Modifier.padding($DP$.dp)"), vars: Cow::Borrowed(&[var("DP", "", true)]), contexts: Cow::Borrowed(&[Context::Expression]) },
    Template { name: s("weight"), description: s("Add weight Modifier"), value: s("androidx.compose.ui.Modifier.weight($WEIGHT$)"), vars: Cow::Borrowed(&[var("WEIGHT", "", true)]), contexts: Cow::Borrowed(&[Context::Expression]) },
];

/// The built-in templates of a language by group, as Settings lists them:
/// Android Studio's Android groups beside IntelliJ's.
pub fn builtin_groups(kotlin: bool) -> impl Iterator<Item = (&'static str, &'static [Template])> {
    use super::android_templates::{JAVA_GROUPS, KOTLIN_GROUPS};
    let compose: &[(&str, &[Template])] = if kotlin { &[("AndroidCompose", COMPOSE)] } else { &[] };
    let android = if kotlin { KOTLIN_GROUPS } else { JAVA_GROUPS };
    android.iter().chain(compose).copied().chain([(if kotlin { "Kotlin" } else { "Java" }, builtin(kotlin))])
}

/// Whether a template is offered: the Compose group's only with Compose.
fn offered(template: &Template, compose: bool) -> bool {
    compose || !COMPOSE.contains(template)
}

/// A template the person made (Settings › Editor › Live Templates, the
/// "user" group, as IntelliJ's): its text's `$NAME$` variables are tab
/// stops in order, a repeated one following the first; it applies in
/// the Kotlin and Java contexts ticked.
#[derive(Clone, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct UserTemplate {
    pub abbreviation: String,
    #[serde(default)]
    pub description: String,
    pub text: String,
    /// Default values by variable name.
    #[serde(default)]
    pub defaults: Vec<(String, String)>,
    /// Expressions by variable name (IntelliJ's Edit Template Variables:
    /// `className()`, `variableOfType("int")`, `escapeString(NAME)`…).
    #[serde(default)]
    pub expressions: Vec<(String, String)>,
    /// Skip if defined: variables not stopped at when their expression
    /// gives a value.
    #[serde(default)]
    pub skip: Vec<String>,
    #[serde(default)]
    pub kotlin: Vec<Context>,
    #[serde(default)]
    pub java: Vec<Context>,
    #[serde(default = "enabled")]
    pub enabled: bool,
    /// The template group it is listed in (empty: IntelliJ's "user").
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub group: String,
}

fn enabled() -> bool {
    true
}

/// The group templates go into unless another is chosen.
pub const USER_GROUP: &str = "user";

impl UserTemplate {
    pub fn group_name(&self) -> &str {
        if self.group.is_empty() { USER_GROUP } else { &self.group }
    }
}

/// The `$NAME$` variables of a template's text in order, once each
/// (`$END$` and `$SELECTION$` aside).
pub fn variables(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find('$') {
        let after = &rest[at + 1..];
        let Some(close) = after.find('$') else { break };
        let name = &after[..close];
        if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            rest = after;
            continue;
        }
        if name != "END" && name != "SELECTION" && !out.iter().any(|n| n == name) {
            out.push(name.to_owned());
        }
        rest = &after[close + 1..];
    }
    out
}

impl UserTemplate {
    /// As a template of a language, when it applies in any of its contexts.
    pub fn template(&self, kotlin: bool) -> Option<Template> {
        let contexts = if kotlin { &self.kotlin } else { &self.java };
        if !self.enabled || contexts.is_empty() || self.abbreviation.is_empty() {
            return None;
        }
        let names = variables(&self.text);
        let vars = names
            .iter()
            .map(|name| {
                let mut default = self.defaults.iter().find(|(n, _)| n == name).map(|(_, d)| d.clone()).unwrap_or_default();
                let expression = self.expressions.iter().find(|(n, _)| n == name).and_then(|(_, e)| parse_expression(e));
                let (mut computed, mut copy_of) = (None, None);
                match expression {
                    Some(Expression::Computed(c)) => computed = Some(c),
                    // Another variable's value: follows it, no stop of its own.
                    Some(Expression::Copy(of)) if names.contains(&of) && of != *name => copy_of = Some(Cow::Owned(of)),
                    Some(Expression::Text(text)) if default.is_empty() => default = text,
                    Some(Expression::Choices(values)) if default.is_empty() => default = values.first().cloned().unwrap_or_default(),
                    _ => {}
                }
                let stop = copy_of.is_none();
                let skip = self.skip.contains(name);
                Var { name: Cow::Owned(name.clone()), default: Cow::Owned(default), stop, copy_of, computed, skip }
            })
            .collect::<Vec<_>>();
        Some(Template {
            name: Cow::Owned(self.abbreviation.clone()),
            description: Cow::Owned(self.description.clone()),
            value: Cow::Owned(self.text.clone()),
            vars: Cow::Owned(vars),
            contexts: Cow::Owned(contexts.clone()),
        })
    }
}

/// What a variable's expression in the person's template works out to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Expression {
    Computed(Computed),
    /// `NAME` / `escapeString(NAME)`: that variable's value.
    Copy(String),
    /// `"text"`: a constant.
    Text(String),
    /// `enum("a", "b")`: values to pick from, the first by default.
    Choices(Vec<String>),
}

/// A template expression, as IntelliJ writes them, of those the editor
/// works out (see [`Computed`]); none for others.
pub fn parse_expression(expression: &str) -> Option<Expression> {
    parse_simple(expression).or_else(|| {
        let node = parse_node(expression)?;
        (matches!(node, Node::Call(..)) && supported(&node)).then(|| Expression::Computed(Computed::Script(intern(expression.trim()))))
    })
}

/// A single function of the code around or of other variables.
fn parse_simple(expression: &str) -> Option<Expression> {
    let e = expression.trim();
    if let Some(text) = e.strip_prefix('"').and_then(|t| t.strip_suffix('"')) {
        return Some(Expression::Text(text.to_owned()));
    }
    let is_name = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') && !s.starts_with(|c: char| c.is_ascii_digit());
    if is_name(e) {
        return Some(Expression::Copy(e.to_owned()));
    }
    let (function, args) = e.split_once('(')?;
    let args = args.strip_suffix(')')?;
    let args: Vec<&str> = if args.trim().is_empty() { Vec::new() } else { args.split(',').map(str::trim).collect() };
    let quoted = |a: &str| a.strip_prefix('"').and_then(|a| a.strip_suffix('"')).map(str::to_owned);
    let case = case_function(function.trim());
    if let (Some(case), [v]) = (case, args.as_slice()) {
        let v = v.trim();
        return is_name(v).then(|| Expression::Computed(Computed::Case(case, intern(v))));
    }
    let var = |i: usize| args.get(i).copied().filter(|a| is_name(a)).map(intern);
    let computed = match (function.trim(), args.as_slice()) {
        ("className" | "kotlinClassName", []) => Computed::ClassName,
        ("methodName" | "kotlinFunctionName", []) => Computed::MethodName,
        ("methodParameters" | "parameterInfo", []) => Computed::ParameterInfo,
        ("functionParameters", []) => Computed::KotlinParameters,
        ("suggestIndexName", []) => Computed::IndexName,
        ("arrayVariable", []) => Computed::VariableOf(Kind::Array),
        ("kotlinVariable", []) => Computed::VariableOf(Kind::Any),
        ("variableOfType" | "suggestFirstVariableName", [ty]) => {
            let ty = ty.trim_matches('"');
            let base = ty.rsplit('.').next().unwrap_or(ty);
            let kind = match base {
                "Object" | "Any" => Kind::Object,
                "Collection" => Kind::Collection,
                "Iterable" => Kind::Iterable,
                "List" => Kind::List,
                "Map" => Kind::Map,
                "int" | "long" | "double" | "float" | "short" | "byte" | "Number" | "Int" | "Long" | "Double" => Kind::Number,
                "" => Kind::Any,
                b if b.ends_with("[]") => Kind::Array,
                _ => return None,
            };
            Computed::VariableOf(kind)
        }
        ("componentTypeOf" | "iterableComponentType" | "guessElementType" | "kotlinComponentType", [a]) if *a == "expectedType()" => Computed::ExpectedElement,
        ("componentTypeOf" | "iterableComponentType" | "guessElementType" | "kotlinComponentType", [_]) => Computed::ElementOf(var(0)?),
        ("typeParameterOf", [_, n]) => Computed::TypeArgument(var(0)?, n.trim_matches('"').parse().ok()?),
        ("typeOfVariable", [_]) => Computed::TypeOf(var(0)?),
        ("subtypes", [inner]) => {
            let v = inner.strip_prefix("typeOfVariable(")?.strip_suffix(')')?.trim();
            Computed::TypeOf(is_name(v).then(|| intern(v))?)
        }
        ("suggestVariableName" | "kotlinSuggestVariableName", [_]) => Computed::NameFor(var(0)?),
        ("escapeString", [_]) => return var(0).map(|v| Expression::Copy(v.to_owned())),
        ("enum", _) if !args.is_empty() => return args.iter().map(|a| quoted(a)).collect::<Option<Vec<_>>>().map(Expression::Choices),
        ("date", []) => Computed::Date(""),
        ("date", [p]) => Computed::Date(intern(&quoted(p)?)),
        ("time", []) => Computed::Time(""),
        ("time", [p]) => Computed::Time(intern(&quoted(p)?)),
        ("user", []) => Computed::User,
        ("fileName", []) => Computed::FileName,
        ("fileNameWithoutExtension", []) => Computed::FileNameWithoutExtension,
        ("currentPackage", []) => Computed::CurrentPackage,
        ("lineNumber", []) => Computed::LineNumber,
        ("clipboard", []) => Computed::Clipboard,
        ("methodReturnType", []) => Computed::MethodReturnType,
        ("filePath", []) => Computed::FilePath,
        ("fileRelativePath", []) => Computed::FileRelativePath,
        ("complete" | "completeSmart" | "classNameComplete", []) => Computed::Complete,
        // DescendantClassesEnumMacro: the second argument picks qualified
        // (`"true"`, the default) or short names in the list, both shortened
        // when inserted here; the third allows abstract classes and
        // interfaces (`"true"` by default).
        ("descendantClassesEnum", [base, rest @ ..]) => {
            let concrete = rest.get(1).is_some_and(|a| !a.trim().trim_matches('"').trim().eq_ignore_ascii_case("true"));
            Computed::Descendants(intern(&quoted(base)?), concrete)
        }
        ("methodParameterTypes", []) => Computed::ParameterTypes,
        ("iterableVariable", []) => Computed::IterableVariable,
        ("castToLeftSideType", []) => Computed::CastToLeftSide,
        // The second argument (whether to print short names, or the class
        // whose members to list) only narrows the list; not supported.
        ("annotated", [a]) => Computed::Annotated(intern(&quoted(a)?)),
        ("anonymousSuper", []) => Computed::AnonymousSuper,
        _ => return None,
    };
    Some(Expression::Computed(computed))
}

/// A variable name the computed values can keep, each one once.
fn intern(name: &str) -> &'static str {
    static NAMES: RwLock<Vec<&'static str>> = RwLock::new(Vec::new());
    if let Some(found) = NAMES.read().unwrap().iter().find(|n| **n == name) {
        return found;
    }
    let leaked: &'static str = Box::leak(name.to_owned().into_boxed_str());
    NAMES.write().unwrap().push(leaked);
    leaked
}

/// The person's templates and the built-in ones turned off
/// (`Kotlin/sout`, `Java/fori`).
#[derive(Clone, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct CustomTemplates {
    #[serde(default)]
    pub user: Vec<UserTemplate>,
    #[serde(default)]
    pub disabled: Vec<String>,
    /// Template groups made with no templates in them yet.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub groups: Vec<String>,
}

impl CustomTemplates {
    /// A built-in template's key in `disabled`.
    pub fn key(kotlin: bool, name: &str) -> String {
        format!("{}/{name}", if kotlin { "Kotlin" } else { "Java" })
    }

    pub fn is_enabled(&self, kotlin: bool, name: &str) -> bool {
        !self.disabled.contains(&Self::key(kotlin, name))
    }

    /// The person's template groups, "user" first, then by name.
    pub fn group_names(&self) -> Vec<String> {
        let mut names: Vec<String> = self.user.iter().map(|t| t.group_name().to_owned()).chain(self.groups.iter().cloned()).collect();
        names.push(USER_GROUP.to_owned());
        names.sort_by(|a, b| (a != USER_GROUP, a.to_lowercase()).cmp(&(b != USER_GROUP, b.to_lowercase())));
        names.dedup();
        names
    }
}

static CUSTOM: RwLock<CustomTemplates> = RwLock::new(CustomTemplates { user: Vec::new(), disabled: Vec::new(), groups: Vec::new() });

/// The templates settings, as saved: what the editor expands from now on.
pub fn set_custom(custom: CustomTemplates) {
    *CUSTOM.write().unwrap() = custom;
}

pub fn custom() -> CustomTemplates {
    CUSTOM.read().unwrap().clone()
}

/// The templates of a language that are on: the person's first (one
/// can take a built-in's abbreviation), then the built-in ones.
pub fn templates(kotlin: bool) -> Vec<Template> {
    templates_in(&CUSTOM.read().unwrap(), kotlin)
}

fn templates_in(custom: &CustomTemplates, kotlin: bool) -> Vec<Template> {
    let mut out: Vec<Template> = custom.user.iter().filter_map(|u| u.template(kotlin)).collect();
    // (IntelliJ's own first: they win an abbreviation both have.)
    let groups = builtin_groups(kotlin).filter(|(g, _)| matches!(*g, "Kotlin" | "Java")).chain(builtin_groups(kotlin).filter(|(g, _)| !matches!(*g, "Kotlin" | "Java")));
    out.extend(groups.flat_map(|(_, templates)| templates).filter(|t| custom.is_enabled(kotlin, &t.name)).cloned());
    out
}

impl Template {
    /// A surround template (`$SELECTION$` in it): it wraps the selection
    /// (Code › Surround With… / Surround with Live Template) and doesn't
    /// expand from its abbreviation.
    pub fn surrounds(&self) -> bool {
        self.value.contains("$SELECTION$")
    }
}

/// The template an abbreviation expands to here; `compose`: the file is in
/// a Compose module.
pub fn find(kotlin: bool, abbreviation: &str, contexts: &[Context], compose: bool) -> Option<Template> {
    templates(kotlin).into_iter().find(|t| t.name == abbreviation && !t.surrounds() && offered(t, compose) && t.contexts.iter().any(|c| contexts.contains(c)))
}

/// The surround templates of a language that are on, once per
/// abbreviation (the person's first).
pub fn surrounding(kotlin: bool, compose: bool) -> Vec<Template> {
    let mut out: Vec<Template> = Vec::new();
    for t in templates(kotlin) {
        if t.surrounds() && offered(&t, compose) && !out.iter().any(|o| o.name == t.name) {
            out.push(t);
        }
    }
    out
}

/// IntelliJ's toShortenFQNames: each qualified class name in the
/// template's text and defaults (`java.util.concurrent.Callable`) becomes
/// its simple name; the names to import (none for `java.lang` and
/// `kotlin`).
pub fn shortened(template: &Template) -> (Template, Vec<String>) {
    static FQN: std::sync::LazyLock<regex::Regex> =
        std::sync::LazyLock::new(|| regex::Regex::new(r"\b(?:java|javax|kotlin|android|androidx)(?:\.[a-z_][a-z0-9_]*)*\.([A-Z][A-Za-z0-9_]*)\b").unwrap());
    let mut imports: Vec<String> = Vec::new();
    let mut short = |text: &str| -> String {
        FQN.replace_all(text, |c: &regex::Captures| {
            let qualified = c[0].to_owned();
            let package = &qualified[..qualified.len() - c[1].len() - 1];
            if package != "java.lang" && package != "kotlin" && !imports.contains(&qualified) {
                imports.push(qualified.clone());
            }
            c[1].to_owned()
        })
        .into_owned()
    };
    let value = short(&template.value);
    let vars: Vec<Var> = template.vars.iter().map(|v| Var { default: Cow::Owned(short(&v.default)), ..v.clone() }).collect();
    (Template { value: Cow::Owned(value), vars: Cow::Owned(vars), ..template.clone() }, imports)
}

/// The templates code completion offers for the word typed before the
/// caret, as IntelliJ's `LiveTemplateCompletionContributor`: those that
/// apply here whose abbreviation starts with it (`so` → `sout`, `soutv`).
/// Nothing for an empty word.
pub fn completing(kotlin: bool, typed: &str, contexts: &[Context], compose: bool) -> Vec<Template> {
    if typed.is_empty() {
        return Vec::new();
    }
    let mut out: Vec<Template> = Vec::new();
    for t in templates(kotlin) {
        if t.name.starts_with(typed) && !t.surrounds() && offered(&t, compose) && t.contexts.iter().any(|c| contexts.contains(c)) && !out.iter().any(|o| o.name == t.name) {
            out.push(t);
        }
    }
    out
}

/// Whether any template's abbreviation starts with the word: when none
/// does, completion needn't work out where the caret is.
pub fn any_starts_with(kotlin: bool, typed: &str) -> bool {
    !typed.is_empty() && templates(kotlin).iter().any(|t| t.name.starts_with(typed) && !t.surrounds())
}

/// The completion command that expands the template just completed.
pub const EXPAND_COMMAND: &str = "junction.expandLiveTemplate";

/// A template written out: its text, each tab stop's ranges (a variable
/// with its copies), and where `$END$` is.
#[derive(Debug, PartialEq, Eq)]
pub struct Expansion {
    pub text: String,
    pub stops: Vec<Vec<Range<usize>>>,
    /// The variable each stop fills in.
    pub names: Vec<String>,
    pub end: usize,
}

/// Writes a template out at a line indented `indent`: each following line
/// indented by its brace depth in steps of `unit`.
pub fn expand(template: &Template, indent: &str, unit: &str) -> Expansion {
    expand_around(template, "", indent, unit)
}

/// `expand` with `selection` at `$SELECTION$`: its lines keep their
/// indentation relative to each other, at the template's level there.
pub fn expand_around(template: &Template, selection: &str, indent: &str, unit: &str) -> Expansion {
    let selection_lines: Vec<&str> = selection.trim_end_matches('\n').split('\n').collect();
    let base = selection_lines.iter().filter(|l| !l.trim().is_empty()).map(|l| l.len() - l.trim_start().len()).min().unwrap_or(0);
    let value_of = |name: &str| -> &str {
        let var = template.vars.iter().find(|v| v.name == name);
        let source = var.and_then(|v| v.copy_of.as_deref()).and_then(|c| template.vars.iter().find(|v| v.name == c));
        source.or(var).map_or("", |v| &v.default)
    };
    let mut out = String::new();
    let mut ranges: Vec<(&str, Range<usize>)> = Vec::new();
    let mut end = None;
    let mut depth: usize = 0;
    for (n, line) in template.value.split('\n').enumerate() {
        let line = if n == 0 { line } else { line.trim_start() };
        let closing = line.starts_with('}');
        // A chained call's next line is a continuation.
        let level = if closing { depth.saturating_sub(1) } else { depth + usize::from(line.starts_with('.')) };
        if n > 0 {
            out.push('\n');
            if !line.trim().is_empty() || line.contains("$END$") {
                out.push_str(indent);
                out.push_str(&unit.repeat(level));
            }
        }
        let mut rest = line;
        while let Some(at) = rest.find('$') {
            let after = &rest[at + 1..];
            let Some(close) = after.find('$') else { break };
            let name = &after[..close];
            if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                out.push_str(&rest[..at + 1]);
                rest = after;
                continue;
            }
            out.push_str(&rest[..at]);
            match name {
                "END" => end = Some(out.len()),
                "SELECTION" => {
                    for (i, l) in selection_lines.iter().enumerate() {
                        let l = l.get(base..).unwrap_or(l.trim_start());
                        if i > 0 {
                            out.push('\n');
                            if !l.trim().is_empty() {
                                out.push_str(indent);
                                out.push_str(&unit.repeat(if n == 0 { 0 } else { level }));
                            }
                        }
                        out.push_str(if i == 0 { l.trim_start() } else { l });
                    }
                }
                _ => {
                    let start = out.len();
                    out.push_str(value_of(name));
                    ranges.push((name, start..out.len()));
                }
            }
            rest = &after[close + 1..];
        }
        out.push_str(rest);
        depth = (depth + line.matches('{').count()).saturating_sub(line.matches('}').count());
    }
    let (stops, names) = template
        .vars
        .iter()
        .filter(|v| v.stop)
        .map(|v| {
            let copies: Vec<&str> = template.vars.iter().filter(|c| c.copy_of.as_deref() == Some(&*v.name)).map(|c| &*c.name).collect();
            let places: Vec<Range<usize>> = ranges.iter().filter(|(n, _)| *n == v.name || copies.contains(n)).map(|(_, r)| r.clone()).collect();
            (places, v.name.to_string())
        })
        .filter(|(r, _)| !r.is_empty())
        .unzip();
    let end = end.unwrap_or(out.len());
    Expansion { text: out, stops, names, end }
}

/// A template being filled in, in document offsets.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Session {
    pub stops: Vec<Vec<Range<usize>>>,
    pub current: usize,
    pub end: usize,
}

/// The copies of the current variable to update after it was typed in:
/// the range of the text to replace, its new text, and where the caret
/// goes after.
#[derive(Debug, PartialEq, Eq)]
pub struct Mirror {
    pub range: Range<usize>,
    pub text: String,
    pub caret: usize,
}

fn shift(at: usize, from: usize, delta: isize) -> usize {
    if at >= from { (at as isize + delta).max(0) as usize } else { at }
}

impl Session {
    /// The session of an expansion inserted at `at`.
    pub fn new(expansion: &Expansion, at: usize) -> Self {
        let stops = expansion.stops.iter().map(|g| g.iter().map(|r| r.start + at..r.end + at).collect()).collect();
        Session { stops, current: 0, end: expansion.end + at }
    }

    /// The current variable's first range (to select), if any.
    pub fn selection(&self) -> Option<Range<usize>> {
        self.stops.get(self.current).and_then(|g| g.first().cloned())
    }

    /// The current variable, for Select All with the caret in it.
    pub fn around(&self, caret: usize) -> Option<Range<usize>> {
        self.selection().filter(|r| r.start <= caret && caret <= r.end)
    }

    /// Where Home (or End, `start` false) goes with the caret in the current
    /// variable: its start or end. `None` once there: the line's then.
    pub fn edge(&self, caret: usize, start: bool) -> Option<usize> {
        self.around(caret).map(|r| if start { r.start } else { r.end }).filter(|&edge| edge != caret)
    }

    /// To the next variable; `None` past the last (the session ends at
    /// `end`).
    pub fn next(&mut self) -> Option<Range<usize>> {
        self.current += 1;
        self.selection()
    }

    pub fn previous(&mut self) -> Option<Range<usize>> {
        self.current = self.current.saturating_sub(1);
        self.selection()
    }

    /// The text changed from `old` to `new` (the caret now at `caret`).
    /// `None`: the edit was outside the current variable (the session
    /// ends). Otherwise the copies to update, if they differ now.
    pub fn edited(&mut self, old: &str, new: &str, caret: usize) -> Option<Option<Mirror>> {
        if old == new {
            return Some(None);
        }
        let caret = caret.min(new.len());
        let mut prefix = old.bytes().zip(new.bytes()).take_while(|(a, b)| a == b).count().min(caret);
        while !old.is_char_boundary(prefix) || !new.is_char_boundary(prefix) {
            prefix -= 1;
        }
        let max_suffix = (old.len() - prefix).min(new.len() - prefix).min(new.len() - caret);
        let mut suffix = old.bytes().rev().zip(new.bytes().rev()).take_while(|(a, b)| a == b).count().min(max_suffix);
        while !old.is_char_boundary(old.len() - suffix) || !new.is_char_boundary(new.len() - suffix) {
            suffix -= 1;
        }
        let edit = prefix..old.len() - suffix;
        let delta = new.len() as isize - old.len() as isize;
        let group = self.stops.get(self.current)?;
        let primary = group.iter().position(|r| r.start <= edit.start && edit.end <= r.end)?;
        // Everything after the edit moves; the variable edited grows.
        for (g, ranges) in self.stops.iter_mut().enumerate() {
            for (i, r) in ranges.iter_mut().enumerate() {
                if g == self.current && i == primary {
                    r.end = (r.end as isize + delta) as usize;
                } else {
                    *r = shift(r.start, edit.end, delta)..shift(r.end, edit.end, delta);
                }
            }
        }
        self.end = shift(self.end, edit.end, delta);
        let value = new[self.stops[self.current][primary].clone()].to_owned();
        let mirrors: Vec<usize> = (0..self.stops[self.current].len()).filter(|&i| i != primary && new[self.stops[self.current][i].clone()] != value).collect();
        if mirrors.is_empty() {
            return Some(None);
        }
        // One replacement over the copies (and whatever lies between); a
        // position then moves by the growth of every copy ending before it.
        let current = self.current;
        let mut copies: Vec<(usize, Range<usize>)> = mirrors.iter().map(|&i| (i, self.stops[current][i].clone())).collect();
        copies.sort_by_key(|(_, r)| r.start);
        let growth = |r: &Range<usize>| value.len() as isize - r.len() as isize;
        let moved = |pos: usize| -> isize { copies.iter().filter(|(_, r)| r.end <= pos).map(|(_, r)| growth(r)).sum() };
        let span_start = copies.first().map_or(0, |(_, r)| r.start);
        let span_end = copies.iter().map(|(_, r)| r.end).max().unwrap_or(span_start);
        let mut text = String::new();
        let mut last = span_start;
        for (_, r) in &copies {
            text.push_str(&new[last..r.start]);
            text.push_str(&value);
            last = r.end;
        }
        text.push_str(&new[last..span_end]);
        let at = |pos: usize| (pos as isize + moved(pos)) as usize;
        for (g, ranges) in self.stops.iter_mut().enumerate() {
            for (i, x) in ranges.iter_mut().enumerate() {
                if g == current && mirrors.contains(&i) {
                    let start = (x.start as isize + moved(x.start)) as usize;
                    *x = start..start + value.len();
                } else {
                    *x = at(x.start)..at(x.end);
                }
            }
        }
        self.end = at(self.end);
        let caret_after = at(caret) as isize;
        Some(Some(Mirror { range: span_start..span_end, text, caret: caret_after.max(0) as usize }))
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn computes_variables_from_the_scope() {
        use super::*;
        let scope = Scope {
            class_name: "Shop".into(),
            method_name: "sell".into(),
            parameters: vec![("item".into(), "String".into()), ("i".into(), "int".into())],
            variables: vec![("prices".into(), "double[]".into()), ("stock".into(), "Map<String, List<Integer>>".into()), ("names".into(), "List<String>".into())],
            fields: vec![],
            expected: "String[]".into(),
            ..Default::default()
        };
        let java = |name: &str| {
            let t = resolved(builtin(false).iter().find(|t| t.name == name).unwrap(), &scope);
            let (t, _) = shortened(&t);
            expand(&t, "", "  ").text
        };
        assert_eq!(java("soutp"), "System.out.println(\"item = \" + item + \", i = \" + i);");
        assert_eq!(java("soutm"), "System.out.println(\"Shop.sell\");");
        assert_eq!(java("fori"), "for(int j = 0; j < ; j++) {\n  \n}");
        assert_eq!(java("itar"), "for(int j = 0; j < prices.length; j++) {\n  double o = prices[j];\n  \n}");
        assert_eq!(java("iter"), "for (String o : names) {\n  \n}");
        assert_eq!(java("itm"), "for (Map.Entry<String, List<Integer>> entry: stock.entrySet()) {\n  String key = entry.getKey();\n  List<Integer> value = entry.getValue();\n  \n}");
        assert_eq!(java("mx"), "i = Math.max(i, );");
        assert_eq!(java("ifn"), "if (names == null) {\n  \n}");
        assert_eq!(java("inst"), "if (names instanceof List<String>) {\n  List<String> list = (List<String>)names;\n  \n}");
        assert_eq!(java("lazy"), "if (names == null) {\n  names = new List<String>();\n}");
        assert_eq!(java("toar"), "names.toArray(new String[0])");
        assert_eq!(java("itco"), "for(Iterator<String> iterator = names.iterator(); iterator.hasNext(); ) {\n  String s = iterator.next();\n  \n}");
        assert_eq!(name_for_type("String[]").as_deref(), Some("strings"));
        // A name taken here gets a number.
        let item = Scope { variables: vec![("o".into(), "Object".into())], ..scope.clone() };
        let t = resolved(builtin(false).iter().find(|t| t.name == "inst").unwrap(), &item);
        assert_eq!(expand(&t, "", "  ").text, "if (o instanceof Object) {\n  Object o1 = (Object)o;\n  \n}");
        // TYPE is `subtypes(…)`: the stop to offer the subclasses at.
        assert_eq!(subtype_variables(&t), vec![("TYPE", "Object")]);
        assert_eq!(expand(&t, "", "  ").names, vec!["EXPR", "TYPE", "VAR"]);
        let kotlin = Scope { parameters: vec![("tax".into(), "Double".into()), ("items".into(), "List<Item>".into())], ..scope.clone() };
        let kt = |name: &str| expand(&resolved(builtin(true).iter().find(|t| t.name == name).unwrap(), &kotlin), "", "    ").text;
        assert_eq!(kt("soutp"), "println(\"tax = [${tax}], items = [${items}]\")");
        assert_eq!(kt("soutf"), "println(\"Shop.sell\")");
        assert_eq!(element_type("IntArray").as_deref(), Some("Int"));
        assert!(Kind::Iterable.matches("Array<String>") && !Kind::Array.matches("List<Int>"));
    }

    #[test]
    fn offers_templates_starting_with_the_word() {
        let names = |typed, contexts: &[Context]| super::completing(true, typed, contexts, false).into_iter().map(|t| t.name.into_owned()).collect::<Vec<_>>();
        assert_eq!(names("so", &[Context::Statement]), ["sout", "soutv", "soutf", "soutp"]);
        assert!(names("sout", &[Context::Class]).is_empty());
        assert!(names("", &[Context::Statement]).is_empty());
        assert!(super::any_starts_with(false, "fo"));
        assert!(!super::any_starts_with(false, "xyz"));
    }

    use super::*;

    fn template(kotlin: bool, name: &str) -> &'static Template {
        builtin(kotlin).iter().find(|t| t.name == name).unwrap()
    }

    #[test]
    fn surrounds_with_templates() {
        let wl = builtin(false).iter().find(|t| t.name == "WL").unwrap();
        assert!(wl.surrounds() && find(false, "WL", &[Context::Statement], false).is_none());
        let e = expand_around(wl, "    a();\n    if (b) {\n        c();\n    }\n", "    ", "    ");
        assert_eq!(e.text, "$LOCK$.writeLock().lock();\n    try { \n        a();\n        if (b) {\n            c();\n        }\n    } finally {\n        $LOCK$.writeLock().unlock();\n    }\n".replace("$LOCK$", ""));
        assert_eq!(e.stops, vec![vec![0..0, e.text.find(".writeLock().unlock").unwrap()..e.text.find(".writeLock().unlock").unwrap()]]);
        let (c, imports) = shortened(builtin(false).iter().find(|t| t.name == "C").unwrap());
        assert_eq!(imports, ["java.util.concurrent.Callable"]);
        let e = expand_around(&c, "run();", "  ", "  ");
        assert_eq!(e.text, "Callable<Object> callable = new Callable<Object>() {\n    public Object call() throws Exception {\n      run();\n       \n    }\n  };");
        assert_eq!(e.stops.len(), 1);
        let i = builtin(false).iter().find(|t| t.name == "I").unwrap();
        let (i, imports) = shortened(i);
        assert!(imports.is_empty());
        assert_eq!(expand_around(&i, "names", "", "  ").text, "for (Object  : names) {\n  \n}\n");
    }

    #[test]
    fn expands_and_indents() {
        let e = expand(template(true, "iter"), "    ", "    ");
        assert_eq!(e.text, "for (i in iterable) {\n        \n    }");
        // ITERABLE first (the variables' order), then VAR.
        assert_eq!(&e.text[e.stops[0][0].clone()], "iterable");
        assert_eq!(&e.text[e.stops[1][0].clone()], "i");
        assert_eq!(e.end, "for (i in iterable) {\n        ".len());
        let e = expand(template(false, "fori"), "  ", "  ");
        assert_eq!(e.text, "for(int i = 0; i < ; i++) {\n    \n  }");
        assert_eq!(e.stops[0].len(), 3);
        let e = expand(template(true, "soutv"), "", "    ");
        assert_eq!(e.text, "println(\"expr = ${expr}\")");
        // EXPR with its escaped copy.
        assert_eq!(e.stops.len(), 1);
        assert_eq!(e.stops[0].len(), 2);
        assert_eq!(find(true, "sout", &[Context::Statement, Context::Expression], false).map(|t| t.value), Some(s("println($END$)")));
        assert!(find(true, "sout", &[Context::TopLevel], false).is_none());
    }

    #[test]
    fn copies_follow_the_variable() {
        let line = "    ";
        let e = expand(template(false, "fori"), line, "    ");
        let at = line.len();
        let mut text = format!("{line}{}", e.text);
        let mut session = Session::new(&e, at);
        let first = session.selection().unwrap();
        assert_eq!(&text[first.clone()], "i");
        // Type `j` over the selected `i`.
        let old = text.clone();
        text.replace_range(first.clone(), "j");
        let mirror = session.edited(&old, &text, first.start + 1).unwrap().unwrap();
        text.replace_range(mirror.range.clone(), &mirror.text);
        assert_eq!(text, "    for(int j = 0; j < ; j++) {\n        \n    }");
        assert_eq!(mirror.caret, first.start + 1);
        // On to LIMIT, then typing `10` there.
        let limit = session.next().unwrap();
        assert_eq!(limit, text.find("< ;").unwrap() + 2..text.find("< ;").unwrap() + 2);
        let old = text.clone();
        text.insert_str(limit.start, "10");
        assert_eq!(session.edited(&old, &text, limit.start + 2), Some(None));
        assert_eq!(session.next(), None);
        assert_eq!(&text[session.end - 8..session.end], "        ");
        // An edit outside the variable ends the session.
        let mut session = Session::new(&e, at);
        let old = format!("{line}{}", e.text);
        let mut moved = old.clone();
        moved.insert(0, 'x');
        assert_eq!(session.edited(&old, &moved, 1), None);
    }

    #[test]
    fn code_and_completion_functions() {
        let user = UserTemplate {
            abbreviation: "rt".into(),
            text: "$R$ $P$ $Q$ $D$ $C$$END$".into(),
            expressions: vec![
                ("R".into(), "methodReturnType()".into()),
                ("P".into(), "filePath()".into()),
                ("Q".into(), "fileRelativePath()".into()),
                ("D".into(), "descendantClassesEnum(\"Animal\")".into()),
                ("C".into(), "completeSmart()".into()),
            ],
            defaults: vec![("C".into(), "x".into())],
            java: vec![Context::Statement],
            enabled: true,
            ..Default::default()
        };
        let scope = Scope {
            return_type: "List<String>".into(),
            file_path: "/p/src/A.java".into(),
            relative_path: "src/A.java".into(),
            descendants: vec![("Animal".into(), false, vec!["Dog".into(), "Cat".into()])],
            ..Default::default()
        };
        let template = user.template(false).unwrap();
        assert_eq!(descendant_bases(&template), vec![("Animal", false)]);
        let t = resolved(&template, &scope);
        assert_eq!(expand(&t, "", "  ").text, "List<String> /p/src/A.java src/A.java Dog x");
        assert_eq!(completion_variables(&t), vec!["C"]);
        assert_eq!(descendant_choices(&t, &scope), vec![("D".to_owned(), vec!["Dog".to_owned(), "Cat".to_owned()])]);
        assert_eq!(parse_expression("complete()"), Some(Expression::Computed(Computed::Complete)));
        assert_eq!(parse_expression("descendantClassesEnum(\"Animal\", \"false\", \"false\")"), Some(Expression::Computed(Computed::Descendants("Animal", true))));
        assert_eq!(parse_expression("descendantClassesEnum(\"Animal\", \"true\", \"TRUE\")"), Some(Expression::Computed(Computed::Descendants("Animal", false))));
        let concrete = Scope { descendants: vec![("Animal".into(), true, vec!["Cat".into()])], ..scope.clone() };
        let only = UserTemplate { expressions: vec![("D".into(), "descendantClassesEnum(\"Animal\", \"true\", \"false\")".into())], text: "$D$".into(), ..user.clone() };
        assert_eq!(expand(&resolved(&only.template(false).unwrap(), &concrete), "", "  ").text, "Cat");
        assert_eq!(parse_expression("classNameComplete()"), Some(Expression::Computed(Computed::Complete)));
        // Nothing found: the defaults.
        assert_eq!(expand(&resolved(&template, &Scope::default()), "", "  ").text, "    x");
    }

    #[test]
    fn user_template_expressions() {
        assert_eq!(parse_expression("className()"), Some(Expression::Computed(Computed::ClassName)));
        assert_eq!(parse_expression(" variableOfType(\"java.util.List\") "), Some(Expression::Computed(Computed::VariableOf(Kind::List))));
        assert_eq!(parse_expression("subtypes(typeOfVariable(X))"), Some(Expression::Computed(Computed::TypeOf("X"))));
        assert_eq!(parse_expression("typeParameterOf(M, 1)"), Some(Expression::Computed(Computed::TypeArgument("M", 1))));
        assert_eq!(parse_expression("componentTypeOf(expectedType())"), Some(Expression::Computed(Computed::ExpectedElement)));
        assert_eq!(parse_expression("escapeString(V)"), Some(Expression::Copy("V".into())));
        assert_eq!(parse_expression("\"TAG\""), Some(Expression::Text("TAG".into())));
        assert_eq!(parse_expression("groovyScript(\"x\")"), None);
        let user = UserTemplate {
            abbreviation: "lg".into(),
            text: "log(\"$M$: $V$\", $VC$);$END$".into(),
            expressions: vec![("M".into(), "methodName()".into()), ("V".into(), "variableOfType(\"int\")".into()), ("VC".into(), "V".into())],
            java: vec![Context::Statement],
            enabled: true,
            ..Default::default()
        };
        let scope = Scope { method_name: "run".into(), variables: vec![("n".into(), "int".into())], ..Default::default() };
        let t = resolved(&user.template(false).unwrap(), &scope);
        let e = expand(&t, "", "  ");
        assert_eq!(e.text, "log(\"run: n\", n);");
        // VC follows V: one stop with both places.
        assert_eq!(e.names, vec!["M", "V"]);
        assert_eq!(e.stops[1].len(), 2);
        // Skip if defined: M has a value, so no stop.
        let skipping = UserTemplate { skip: vec!["M".into()], ..user.clone() };
        assert_eq!(expand(&resolved(&skipping.template(false).unwrap(), &scope), "", "  ").names, vec!["V"]);
        assert_eq!(parse_expression("enum(\"debug\", \"info\")"), Some(Expression::Choices(vec!["debug".into(), "info".into()])));
        assert_eq!(parse_expression("date(\"yyyy\")"), Some(Expression::Computed(Computed::Date("yyyy"))));
        assert_eq!(chrono_pattern("yyyy-MM-dd HH:mm 'x'"), "%Y-%m-%d %H:%M 'x'");
        assert_eq!(recase(Case::Camel, "foo-bar baz"), "fooBarBaz");
        assert_eq!(recase(Case::Snake, "fooBarBaz"), "foo_bar_baz");
        assert_eq!(recase(Case::UpperUnderscore, "maxCount"), "MAX_COUNT");
        assert_eq!(recase(Case::LowerDash, "MyView"), "my-view");
        assert_eq!(recase(Case::Capitalize, "name"), "Name");
        let files = UserTemplate {
            abbreviation: "hdr".into(),
            text: "// $F$ in $P$ ($L$), $C$: $K$ $E$".into(),
            expressions: vec![
                ("F".into(), "fileNameWithoutExtension()".into()),
                ("P".into(), "currentPackage()".into()),
                ("L".into(), "lineNumber()".into()),
                ("C".into(), "capitalizeAndUnderscore(F)".into()),
                ("K".into(), "clipboard()".into()),
                ("E".into(), "enum(\"a\", \"b\")".into()),
            ],
            java: vec![Context::Statement],
            enabled: true,
            ..Default::default()
        };
        let here = Scope { file_name: "MainView.java".into(), package: "com.x".into(), line: 7, clipboard: "copied".into(), ..Default::default() };
        assert_eq!(expand(&resolved(&files.template(false).unwrap(), &here), "", "  ").text, "// MainView in com.x (7), MAIN_VIEW: copied a");
    }

    #[test]
    fn more_user_template_functions() {
        let user = |text: &str, expressions: Vec<(&str, &str)>| UserTemplate {
            abbreviation: "t".into(),
            text: text.into(),
            expressions: expressions.into_iter().map(|(a, b)| (a.into(), b.into())).collect(),
            java: vec![Context::Statement],
            enabled: true,
            ..Default::default()
        };
        let run = |u: &UserTemplate, scope: &Scope| expand(&resolved(&u.template(false).unwrap(), scope), "", "  ").text;
        let scope = Scope {
            parameters: vec![("id".into(), "int".into()), ("names".into(), "List<String>".into())],
            variables: vec![("flag".into(), "boolean".into()), ("counts".into(), "Map<String, Integer>".into())],
            expected: "Runnable?".into(),
            annotated: vec![("org.junit.Test".into(), vec!["com.x.FooTest".into(), "testBar".into()])],
            ..Default::default()
        };
        assert_eq!(run(&user("$P$", vec![("P", "methodParameterTypes()")]), &scope), "[int, List<String>]");
        // The nearest iterable: the map's key set, before the parameter.
        assert_eq!(run(&user("for ($I$)", vec![("I", "iterableVariable()")]), &scope), "for (counts.keySet())");
        let lists = Scope { variables: vec![], ..scope.clone() };
        assert_eq!(run(&user("$I$", vec![("I", "iterableVariable()")]), &lists), "names");
        assert_eq!(run(&user("$B$", vec![("B", "suggestFirstVariableName(\"java.util.Map\")")]), &scope), "counts");
        assert_eq!(run(&user("new $S$()", vec![("S", "anonymousSuper()")]), &scope), "new Runnable()");
        assert_eq!(run(&user("$A$", vec![("A", "annotated(\"org.junit.Test\")")]), &scope), "com.x.FooTest");
        assert_eq!(run(&user("x = $C$y", vec![("C", "castToLeftSideType()")]), &scope), "x = y");
        assert_eq!(annotation_names(&user("$A$", vec![("A", "annotated(\"org.junit.Test\")")]).template(false).unwrap()), vec!["org.junit.Test"]);
    }

    #[test]
    fn composing_expressions() {
        assert_eq!(parse_expression("concat(F, \"Test\")"), Some(Expression::Computed(Computed::Script("concat(F, \"Test\")"))));
        assert_eq!(parse_expression("concat(F, groovyScript(\"x\"))"), None);
        assert_eq!(parse_expression("substringBefore(F)"), None);
        assert_eq!(parse_expression("regularExpression(F, \"a\""), None);
        let t = UserTemplate {
            abbreviation: "ids".into(),
            text: "$A$|$B$|$C$|$D$|$E$|$G$|$H$|$I$".into(),
            expressions: vec![
                ("A".into(), "concat(capitalize(fileNameWithoutExtension()), \"Test\")".into()),
                ("B".into(), "substringBefore(fileName(), \".\")".into()),
                ("C".into(), "regularExpression(qualifiedClassName(), \"\\\\.\", \"/\")".into()),
                ("D".into(), "firstWord(\"hello big world\")".into()),
                ("E".into(), "underscoresToCamelCase(\"MAX_COUNT\")".into()),
                ("G".into(), "concat(lineCommentStart(), \" \", spacesToUnderscores(\"a b\"), blockCommentEnd())".into()),
                ("H".into(), "substringBefore(\".x\", \".\")".into()),
                ("I".into(), "snakeCase(concat(A, \"Case\"))".into()),
            ],
            java: vec![Context::Statement],
            enabled: true,
            ..Default::default()
        };
        let here = Scope { file_name: "mainView.java".into(), package: "com.x".into(), class_name: "MainView".into(), ..Default::default() };
        // H is empty, so its default (none) stays.
        assert_eq!(expand(&resolved(&t.template(false).unwrap(), &here), "", "  ").text, "MainViewTest|mainView|com/x/MainView|hello|maxCount|// a_b*/||main_view_test_case");
    }

    #[test]
    fn the_persons_templates_come_first() {
        let custom = CustomTemplates {
            user: vec![UserTemplate {
                abbreviation: "logd".into(),
                description: "Log.d".into(),
                text: "Log.d($TAG$, \"$MSG$: ${$MSG$}\")$END$".into(),
                defaults: vec![("TAG".into(), "TAG".into())],
                expressions: vec![],
                skip: vec![],
                kotlin: vec![Context::Statement],
                java: vec![],
                enabled: true,
                group: String::new(),
            }],
            disabled: vec![CustomTemplates::key(true, "sout")],
            groups: Vec::new(),
        };
        let kotlin = templates_in(&custom, true);
        assert_eq!(kotlin[0].name, "logd");
        assert!(!kotlin.iter().any(|t| t.name == "sout"));
        assert!(templates_in(&custom, false).iter().any(|t| t.name == "sout"));
        // (Java's `logd` is Android's, not the person's Kotlin one.)
        assert!(templates_in(&custom, false).iter().any(|t| t.name == "logd" && t.value.ends_with(';')));
        assert_eq!(variables(&custom.user[0].text), ["TAG", "MSG"]);
        let e = expand(&kotlin[0], "", "    ");
        assert_eq!(e.text, "Log.d(TAG, \": ${}\")");
        // TAG, then MSG with its repeat.
        assert_eq!(e.stops.len(), 2);
        assert_eq!(e.stops[1].len(), 2);
        assert_eq!(e.end, e.text.len());
        let off = CustomTemplates { user: vec![UserTemplate { enabled: false, ..custom.user[0].clone() }], disabled: Vec::new(), groups: Vec::new() };
        assert!(templates_in(&off, true).iter().all(|t| t.name != "logd" || t.value.starts_with("android.")));
    }

    #[test]
    fn longer_copies_move_what_follows() {
        let e = expand(template(true, "soutv"), "", "    ");
        let mut text = e.text.clone();
        let mut session = Session::new(&e, 0);
        let r = session.selection().unwrap();
        let old = text.clone();
        text.replace_range(r.clone(), "count");
        let m = session.edited(&old, &text, r.start + 5).unwrap().unwrap();
        text.replace_range(m.range.clone(), &m.text);
        assert_eq!(text, "println(\"count = ${count}\")");
        assert_eq!(&text[m.caret - 5..m.caret], "count");
        assert_eq!(session.end, text.len());
    }

    #[test]
    fn select_all_and_line_ends_stay_in_the_variable() {
        // val [name] = name
        let session = Session { stops: vec![vec![4..8, 11..15]], current: 0, end: 15 };
        assert_eq!(session.around(4), Some(4..8));
        assert_eq!(session.around(8), Some(4..8));
        assert_eq!(session.around(12), None);
        assert_eq!((session.edge(6, true), session.edge(6, false)), (Some(4), Some(8)));
        assert_eq!((session.edge(4, true), session.edge(8, false)), (None, None));
        assert_eq!((session.edge(3, true), session.edge(12, false)), (None, None));
    }

    #[test]
    fn android_templates_expand() {
        let scope = Scope { class_name: "AVeryLongMainActivityClassName".into(), method_name: "onClick".into(), file_name: "MainActivity.kt".into(), parameters: vec![("view".into(), "View".into()), ("id".into(), "Int".into())], ..Scope::default() };
        let template = |kotlin, name: &str| templates_in(&CustomTemplates::default(), kotlin).into_iter().find(|t| t.name == name).unwrap();
        let text = |kotlin, name: &str| {
            let (t, imports) = shortened(&resolved(&template(kotlin, name), &scope));
            (expand(&t, "", "    ").text, imports)
        };
        assert_eq!(text(true, "logd"), ("Log.d(TAG, \"onClick: \")".to_owned(), vec!["android.util.Log".to_owned()]));
        assert_eq!(text(true, "logm").0, "Log.d(TAG, \"onClick() called with: view = $view, id = $id\")");
        assert_eq!(text(false, "logm").0, "Log.d(TAG, \"onClick() called with: view = [\" + view + \"], id = [\" + id + \"]\");");
        assert_eq!(text(true, "logr").0, "Log.d(TAG, \"onClick() returned: $result\")");
        assert_eq!(text(true, "logt").0, "private const val TAG = \"MainActivity\"");
        assert_eq!(text(false, "logt").0, "private static final String TAG = \"AVeryLongMainActivityCl\";");
        assert_eq!(text(true, "toast").1, ["android.widget.Toast"]);
        assert_eq!(text(true, "IntentView").0, "val intent = Intent()\n    .setAction(Intent.ACTION_VIEW)\n    .setData(Uri.parse())\n\nstartActivity(intent)");
        // In comments only the comment templates; in a class no statements.
        assert!(find(true, "ctrue", &[Context::Comment], false).is_some() && find(true, "logd", &[Context::Comment], false).is_none());
        assert!(find(true, "logd", &[Context::Class], false).is_none());
    }
}
