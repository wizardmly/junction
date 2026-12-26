//! What can be written at the caret in a KDoc or Javadoc comment, as Kotlin's
//! `KDocTagCompletionProvider` and `K2KDocParameterNameContributor` and
//! IntelliJ's `JavadocModCompletionItemProvider` tell: tags, the parameters
//! not described yet, or a reference, which code in the same place stands for.

use std::ops::Range;

use tree_sitter::{Node, Tree};

use super::doc_references::{self, documented};
use super::extract_method::children;
use super::lang::Lang;
use super::{file_facts, java_syntax, kotlin_syntax, nav, overloads, symbols};
use crate::domain::completion::{Candidate, CandidateKind, DocCode, DocPlace, DocTag, Scope};

/// Where the doc comment that `offset` is in starts, by the text alone.
fn comment_start(lang: Lang, text: &str, offset: usize) -> Option<usize> {
    if !matches!(lang, Lang::Java | Lang::Kotlin) {
        return None;
    }
    let before = text.get(..offset)?;
    let start = before.rfind("/**")?;
    let ends = before[start + "/**".len()..].contains("*/") || before.ends_with("/**/");
    (!ends).then_some(start)
}

/// Whether `offset` is in a doc comment.
pub fn is_in(lang: Lang, text: &str, offset: usize) -> bool {
    // `"src/**"` too has a start.
    comment_start(lang, text, offset).is_some_and(|start| file_facts::of(lang, text).prose().iter().any(|c| c.start == start))
}

/// What `offset` of a doc comment takes. `user` is who `@author` names.
pub fn place(lang: Lang, text: &str, offset: usize, explicit: bool, user: Option<&str>) -> Option<DocPlace> {
    let start = comment_start(lang, text, offset)?;
    let comment = file_facts::of(lang, text).prose().iter().find(|c| c.start == start)?.clone();
    let before = &text[start..offset];
    let word = offset - (before.len() - before.trim_end_matches(nav::is_word_char).len());
    // `a.B#c`.
    let whole = offset - (before.len() - before.trim_end_matches(|c: char| nav::is_word_char(c) || matches!(c, '.' | '#')).len());
    let ends = if lang == Lang::Kotlin { kotlin_syntax::doc_end(before) } else { java_syntax::doc_end(before) };
    let doc = Doc { lang, text, comment, tree: symbols::parse(lang, text)? };
    match ends {
        Some(None) => {
            let at = start + before.rfind('@')?;
            let inline = lang == Lang::Java && text[..at].ends_with('{');
            // Kotlin's have the `@` in their names.
            let from = if lang == Lang::Kotlin { at } else { at + 1 };
            Some(DocPlace::Tags { replace: from..offset, tags: if lang == Lang::Kotlin { doc.kotlin_tags() } else { doc.java_tags(inline, user) } })
        }
        Some(Some((from, param))) => {
            let from = start + from;
            let written = text[from..offset].trim_start_matches('[');
            let from = offset - written.len();
            if param {
                let bare = written.trim_start_matches('<');
                return (bare.chars().all(nav::is_word_char)).then(|| DocPlace::Parameters { replace: from..offset, names: doc.parameters(offset) });
            }
            Some(doc.reference(if lang == Lang::Java { whole } else { from }, word, offset))
        }
        None => {
            let line = before.rfind('\n').map_or(before.strip_prefix("/**").unwrap_or(before), |at| before[at + 1..].trim_start().trim_start_matches('*'));
            if !explicit || line.trim_start().starts_with('@') && lang == Lang::Kotlin {
                return None;
            }
            if line.trim().is_empty() {
                let mut tags = if lang == Lang::Kotlin { doc.kotlin_tags() } else { doc.java_tags(false, user) };
                if lang == Lang::Java {
                    tags.iter_mut().for_each(|t| t.name.insert(0, '@'));
                }
                return Some(DocPlace::Tags { replace: offset..offset, tags });
            }
            // Java's text: a class or a member goes in a `{@link}`.
            if lang == Lang::Kotlin || word == offset && !before.ends_with('#') {
                return None;
            }
            let from = if text[..word].ends_with('#') { whole } else { word };
            let mut place = doc.reference(from, word, offset);
            if let DocPlace::Reference { link, .. } = &mut place {
                *link = true;
            }
            Some(place)
        }
    }
}

struct Doc<'a> {
    lang: Lang,
    text: &'a str,
    comment: Range<usize>,
    tree: Tree,
}

/// What a doc comment is on.
#[derive(Clone, Copy, PartialEq)]
enum On {
    Type,
    Function,
    Property,
    Nothing,
}

impl Doc<'_> {
    fn declaration(&self) -> Option<Node<'_>> {
        documented(&self.tree, self.text, &self.comment)
    }

    fn on(&self) -> On {
        match self.declaration().map(|d| d.kind()) {
            Some("function_declaration" | "method_declaration" | "constructor_declaration" | "secondary_constructor" | "compact_constructor_declaration") => On::Function,
            Some("property_declaration" | "field_declaration" | "enum_constant" | "enum_entry" | "constant_declaration") => On::Property,
            Some("type_alias" | "package_declaration") | None => On::Nothing,
            Some(_) => On::Type,
        }
    }

    /// `KDocKnownTag`, in its order, those that fit.
    fn kotlin_tags(&self) -> Vec<DocTag> {
        let on = self.on();
        let declaration = self.declaration();
        let is = |kind: &str| declaration.is_some_and(|d| d.kind() == kind);
        let receiver = || declaration.is_some_and(|d| children(d).iter().any(|c| c.kind() == "receiver_type"));
        let fits = |tag: &str| match tag {
            _ if declaration.is_none() => true,
            "constructor" | "property" => on == On::Type,
            "return" => is("function_declaration"),
            "receiver" => is("function_declaration") && receiver(),
            _ => true,
        };
        let known = ["author", "throws", "exception", "param", "receiver", "return", "see", "since", "constructor", "property", "sample", "suppress"];
        known.into_iter().filter(|t| fits(t)).map(|t| DocTag { name: format!("@{t}"), space: false }).collect()
    }

    /// `JavadocManagerImpl`'s, those that fit (`isValidInContext`), each
    /// followed by what it is likely about.
    fn java_tags(&self, inline: bool, user: Option<&str>) -> Vec<DocTag> {
        if inline {
            const WITH_PARAMETER: &[&str] = &["link", "linkplain", "code", "return", "literal", "value", "index", "summary"];
            let known = ["code", "docRoot", "index", "inheritDoc", "link", "linkplain", "literal", "return", "snippet", "summary", "systemProperty", "value"];
            return known.into_iter().map(|t| DocTag { name: t.to_owned(), space: WITH_PARAMETER.contains(&t) }).collect();
        }
        let declaration = self.declaration();
        let on = self.on();
        let returns = || declaration.is_some_and(|d| d.kind() == "method_declaration" && d.child_by_field_name("type").is_some_and(|t| t.kind() != "void_type"));
        let package = || on == On::Nothing;
        let fits = |tag: &str| match tag {
            "author" | "version" => on == On::Type || package(),
            "deprecated" | "see" | "since" => true,
            "apiNote" | "hidden" | "implNote" | "implSpec" => !package(),
            "exception" | "serialData" | "throws" => on == On::Function,
            "return" => returns(),
            "serial" => matches!(on, On::Type | On::Property),
            "serialField" => on == On::Property,
            _ => false,
        };
        let mut tags = Vec::new();
        let mut add = |name: String| tags.push(DocTag { name, space: true });
        for tag in ["apiNote", "author", "deprecated", "exception", "hidden", "implNote", "implSpec", "param", "return", "see", "serial", "serialData", "serialField", "since", "throws", "version"] {
            if tag == "param" {
                let names = self.parameters(self.comment.start);
                if !names.is_empty() {
                    add(tag.to_owned());
                }
                names.into_iter().for_each(|c| add(format!("param {}", c.name)));
            } else if fits(tag) {
                add(tag.to_owned());
                if let Some(user) = user.filter(|_| tag == "author") {
                    add(format!("author {user}"));
                }
            }
        }
        tags
    }

    /// The parameters and type parameters of what the comment is about that
    /// no `@param` but the one at `at` describes: Kotlin's type parameters
    /// first, Java's last, as `<T>`.
    fn parameters(&self, at: usize) -> Vec<Candidate> {
        let Some(declaration) = self.declaration() else { return Vec::new() };
        let java = self.lang == Lang::Java;
        let written = |n: Node| self.text[n.byte_range()].split_whitespace().collect::<Vec<_>>().join(" ");
        let values = doc_references::parameters(declaration).into_iter().map(|(parameter, name)| {
            let mut c = Candidate::new(&self.text[name.byte_range()], CandidateKind::Parameter, Scope::Local);
            let whole = written(parameter);
            let ty = match java {
                true => whole.strip_suffix(c.name.as_str()).unwrap_or_default().trim_start_matches("final ").trim().to_owned(),
                false => whole.split_once(':').map(|(_, ty)| ty.split(" = ").next().unwrap_or(ty).trim().to_owned()).unwrap_or_default(),
            };
            c.type_text = Some(ty);
            c
        });
        let types = children(declaration).into_iter().filter(|c| c.kind() == "type_parameters").flat_map(children).filter(|c| c.kind() == "type_parameter");
        let types = types.filter_map(|p| children(p).into_iter().find(|c| matches!(c.kind(), "type_identifier" | "identifier"))).map(|name| {
            let name = &self.text[name.byte_range()];
            Candidate::new(if java { format!("<{name}>") } else { name.to_owned() }, CandidateKind::Class, Scope::Local)
        });
        let mut found: Vec<Candidate> = if java { values.chain(types).collect() } else { types.chain(values).collect() };
        let described: Vec<String> = doc_references::names(self.lang, self.text, &self.comment)
            .into_iter()
            .filter(|n| n.param && !(n.range.start <= at && at <= n.range.end))
            .map(|n| if self.text[..n.range.start].ends_with('<') { format!("<{}>", &self.text[n.range]) } else { self.text[n.range].to_owned() })
            .collect();
        found.retain(|c| !described.contains(&c.name));
        found
    }

    /// The reference that starts at `from`, whose last name so far is
    /// `word..offset`.
    fn reference(&self, from: usize, word: usize, offset: usize) -> DocPlace {
        let (before, typed) = (&self.text[from..word], &self.text[word..offset]);
        let member = before.ends_with('#');
        let qualifier = before.trim_end_matches(['.', '#']);
        let around = self.classes_around();
        let owners: Vec<&str> = match qualifier {
            "" if member => around.iter().map(String::as_str).collect(),
            "" => Vec::new(),
            _ => vec![qualifier],
        };
        let codes = if owners.is_empty() { vec![self.code("", typed)] } else { owners.iter().map(|owner| self.code(&format!("{owner}."), typed)).collect() };
        let tag = self.text[self.comment.start..from].trim_end().rsplit(|c: char| c.is_whitespace() || c == '{').next().unwrap_or_default();
        DocPlace::Reference {
            replace: word..offset,
            codes,
            qualifier: (!qualifier.is_empty()).then(|| qualifier.to_owned()),
            types: self.lang == Lang::Java && !member,
            exceptions: matches!(tag, "@throws" | "@exception"),
            parameters: if self.lang == Lang::Kotlin && qualifier.is_empty() { self.parameters(self.comment.start) } else { Vec::new() },
            link: false,
            start: from,
        }
    }

    /// The classes whose members the comment names, from the inside.
    fn classes_around(&self) -> Vec<String> {
        let line = |at: usize| self.text[..at].matches('\n').count() as u32;
        let (from, symbols) = (line(self.comment.start), symbols::extract_shared(self.lang, self.text));
        let mut out: Vec<String> = symbols.iter().filter(|s| s.kind.is_type() && s.line <= from && from <= s.end_line).map(|s| s.name.clone()).collect();
        out.reverse();
        if self.on() == On::Type
            && let Some(name) = doc_references::name_of_documented(&self.tree, self.text, &self.comment)
        {
            let name = &self.text[name..];
            out.insert(0, name[..name.find(|c| !nav::is_word_char(c)).unwrap_or(name.len())].to_owned());
        }
        out
    }

    /// The file with `qualifier` and `typed` as code where the comment sees
    /// it from: in the class it is about, else beside what it is about.
    fn code(&self, qualifier: &str, typed: &str) -> DocCode {
        let kotlin = self.lang == Lang::Kotlin;
        let class = self.declaration().filter(|_| self.on() == On::Type);
        let body = class.and_then(|c| children(c).into_iter().find(|b| b.kind().ends_with("_body")));
        let ends = body.map(|b| b.end_byte() - 1).filter(|at| self.text[*at..].starts_with('}'));
        let (at, open, close) = match (class, ends) {
            (_, Some(at)) => (at, if body.is_some_and(|b| b.kind().starts_with("enum")) { ";" } else { "" }, ""),
            (Some(class), None) => (class.end_byte(), " {", "}"),
            (None, None) => (self.comment.start, "", ""),
        };
        let head = if kotlin { "fun" } else { "void" };
        let text = format!("{}{open} {head} {NAME}() {{ {qualifier}{typed}", &self.text[..at]);
        let caret = text.len();
        DocCode { text: format!("{text} }}{close} {}", &self.text[at..]), caret }
    }
}

/// What the function around that code is called.
pub const NAME: &str = "junctionDocReference";

/// The parameter types of a Java method's `tail` as a reference to it has
/// them: erased.
pub fn erased(tail: &str) -> Vec<String> {
    let bare = |ty: &str| {
        let mut depth = 0;
        let kept: String = ty.chars().filter(|c| {
            depth += i32::from(*c == '<');
            let keep = depth == 0;
            depth -= i32::from(*c == '>');
            keep
        }).collect();
        let end = kept.find(|c: char| !(nav::is_word_char(c) || c == '.')).unwrap_or(kept.len());
        // `T... all`, whose dots a name may have.
        let name = kept[..end].trim_end_matches('.');
        let rest = &kept[name.len()..];
        format!("{}{rest}", if overloads::is_type_parameter(name) { "Object" } else { name })
    };
    crate::domain::completion::parameter_types(tail).iter().map(|ty| bare(ty.rsplit_once(' ').map_or(ty.as_str(), |(before, last)| if before.starts_with('@') || before == "final" { last } else { ty }))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(lang: Lang, text: &str, explicit: bool) -> Option<(DocPlace, String)> {
        let caret = text.find('|').unwrap();
        let text = text.replacen('|', "", 1);
        let place = place(lang, &text, caret, explicit, Some("me"))?;
        let replace = match &place {
            DocPlace::Tags { replace, .. } | DocPlace::Parameters { replace, .. } | DocPlace::Reference { replace, .. } => replace.clone(),
        };
        Some((place, text[replace].to_owned()))
    }

    fn names(lang: Lang, text: &str) -> String {
        match at(lang, text, true) {
            Some((DocPlace::Tags { tags, .. }, typed)) => format!("{typed}: {}", tags.iter().map(|t| t.name.as_str()).collect::<Vec<_>>().join(", ")),
            Some((DocPlace::Parameters { names, .. }, typed)) => format!("{typed}: {}", names.iter().map(|t| t.name.as_str()).collect::<Vec<_>>().join(", ")),
            Some((DocPlace::Reference { codes, .. }, typed)) => {
                let code = |c: &DocCode| c.text[..c.caret].rsplit("{ ").next().unwrap().to_owned();
                format!("{typed}: code {}", codes.iter().map(code).collect::<Vec<_>>().join(", "))
            }
            None => "-".to_owned(),
        }
    }

    // `KDocCompletionTest`'s data (`kdoc/TagName*.kt`, `ParamTag.kt`…).
    #[test]
    fn kdoc() {
        let of = |text: &str| names(Lang::Kotlin, text);
        assert_eq!(of("/**\n * @|\n */\nfun f(x: Int): Int {\n}\n"), "@: @author, @throws, @exception, @param, @return, @see, @since, @sample, @suppress");
        assert_eq!(of("/** | */\nfun Int.f(): Int {\n}\n"), ": @author, @throws, @exception, @param, @receiver, @return, @see, @since, @sample, @suppress");
        assert_eq!(of("/**\n * @p|\n */\nclass C<T> {\n}\n"), "@p: @author, @throws, @exception, @param, @see, @since, @constructor, @property, @sample, @suppress");
        assert_eq!(of("/**\n * p|\n */\nfun f(x: Int): Int {\n}\n"), "-");
        assert_eq!(of("/**\n * @param |\n */\nfun <T> foo(xyzzy: Int, vararg foobar: String) {\n}\n"), ": T, xyzzy, foobar");
        assert_eq!(of("/**\n * @param xyzzy This is a xyzzy\n * @param f|\n */\nfun foo(xyzzy: Int, foobar: String) {\n}\n"), "f: foobar");
        assert_eq!(of("/**\n * @param f.xy|\n */\nfun foo(xyzzy: Int, foobar: String) {\n}\n"), "-");
        assert_eq!(of("/**\n * [A.fo|]\n */\nfun test() {}\n"), "fo: code A.fo");
        assert_eq!(of("/**\n * See [te| and more\n */\nfun test() {}\n"), "te: code te");
        assert_eq!(of("/**\n * @see some| thing\n */\nclass Foo(private val someProperty: Int)\n"), "some: code some");
        // Code, not links.
        assert_eq!(of("/**\n * `[A|`\n */\nfun test() {}\n"), "-");
        assert_eq!(of("/* [A| */\nfun test() {}\n"), "-");
        assert_eq!(of("val a = \"src/**/[a|\"\n"), "-");
        assert_eq!(of("/** Done. */\nfun test() { [a| }\n"), "-");
        assert!(at(Lang::Kotlin, "/**\n * |\n */\nfun f() {}\n", false).is_none());
    }

    // `JavadocCompletionTest`.
    #[test]
    fn javadoc() {
        let of = |text: &str| names(Lang::Java, text);
        assert_eq!(of("/**\n * @|\n */\nclass C {}\n"), ": apiNote, author, author me, deprecated, hidden, implNote, implSpec, see, serial, since, version");
        assert_eq!(of("class C {\n  /**\n   * @|\n   */\n  int a;\n}\n"), ": apiNote, deprecated, hidden, implNote, implSpec, see, serial, serialField, since");
        assert_eq!(of("class C {\n  /**\n   * @|\n   */\n  int a() { return 0; }\n}\n"), ": apiNote, deprecated, exception, hidden, implNote, implSpec, return, see, serialData, since, throws");
        assert_eq!(of("class C {\n  /**\n   * @par|\n   */\n  void a(int one, final String two) {}\n}\n"), "par: apiNote, deprecated, exception, hidden, implNote, implSpec, param, param one, param two, see, serialData, since, throws");
        assert_eq!(of("class C {\n  /** A {@li| */\n  void a() {}\n}\n"), "li: code, docRoot, index, inheritDoc, link, linkplain, literal, return, snippet, summary, systemProperty, value");
        let two = |line: &str| of(&format!("class C {{\n  /**\n   * @param a\n   * {line}\n   */\n  <A, B> void f(int a, int b) {{}}\n}}\n"));
        assert_eq!(two("@param |"), ": b, <A>, <B>");
        assert_eq!(two("@param <|"), "<: b, <A>, <B>");
        assert_eq!(two("@see Ma|"), "Ma: code Ma");
        assert_eq!(two("{@link #f|}"), "f: code C.f");
        assert_eq!(two("{@link java.util.Map#pu|}"), "pu: code java.util.Map.pu");
        assert_eq!(two("{@link #f(Str|"), "Str: code Str");
        // In plain text, what a link could be to.
        assert_eq!(two("some Ma|"), "Ma: code Ma");
        assert_eq!(two("some Map#pu|"), "pu: code Map.pu");
        assert!(at(Lang::Java, "/** Ma| */\nclass C {}\n", false).is_none());
    }

    #[test]
    fn the_code_is_where_the_comment_sees_from() {
        let code = |lang: Lang, text: &str| match at(lang, text, true) {
            Some((DocPlace::Reference { codes, .. }, _)) => codes[0].text.clone(),
            _ => panic!("no reference"),
        };
        assert_eq!(code(Lang::Kotlin, "/** [a|] */\nclass C(val ab: Int)\n"), "/** [a] */\nclass C(val ab: Int) { fun junctionDocReference() { a }} \n");
        assert_eq!(code(Lang::Kotlin, "/** [a|] */\nenum class C { A, B }\n"), "/** [a] */\nenum class C { A, B ; fun junctionDocReference() { a } }\n");
        assert_eq!(code(Lang::Kotlin, "class C {\n  /** [a|] */\n  fun f() {}\n}\n"), "class C {\n   fun junctionDocReference() { a } /** [a] */\n  fun f() {}\n}\n");
        assert_eq!(code(Lang::Java, "/** {@link #a|} */\nclass C {\n  int ab;\n}\n"), "/** {@link #a} */\nclass C {\n  int ab;\n void junctionDocReference() { C.a } }\n");
    }

    #[test]
    fn a_methods_types_are_erased() {
        assert_eq!(erased("(List<String> names, int[] at, T value, Map.Entry<K, V> entry, String... rest)"), ["List", "int[]", "Object", "Map.Entry", "String..."]);
        assert_eq!(erased("()"), Vec::<String>::new());
    }
}
