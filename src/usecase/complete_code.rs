//! Basic completion (IntelliJ's Ctrl+Space and autopopup) from the code
//! model: members after `x.`, otherwise locals, the file's and project's
//! declarations, library declarations and keywords; a picked class not yet
//! visible to the file brings its import.

use std::ops::Range;

use crate::domain::completion::{self, Candidate, CandidateKind, CodeModel, Scope};
use crate::domain::imports::{self, ImportStyle};
use crate::domain::string_template::ShortTemplate;

/// The popup's content: what the pick replaces, and the candidates with
/// the import each one adds.
#[derive(Debug, Default)]
pub struct Completions {
    pub replace: Range<usize>,
    pub items: Vec<Completion>,
    /// Nothing but these can stand there: no template either.
    pub only: bool,
    /// Kotlin's `"$name"` they are typed in.
    pub template: Option<ShortTemplate>,
}

#[derive(Debug)]
pub struct Completion {
    pub candidate: Candidate,
    /// (byte offset, text) to insert for the candidate's import.
    pub import: Option<(usize, String)>,
    /// Picking it puts braces around the string template it is typed in.
    pub braces: bool,
}

/// How many candidates the popup lists.
const LIMIT: usize = 100;

/// After `x.`: all of what the receiver has, a list's extensions included.
const MEMBER_LIMIT: usize = 1000;

/// Kotlin's that an expression, such as a template's, starts with.
const EXPRESSION_KEYWORDS: &[&str] = &["false", "if", "null", "object", "return", "super", "this", "throw", "true", "try", "when"];

/// `explicit`: Ctrl+Space, which lists candidates for an empty prefix too.
pub fn complete(model: &dyn CodeModel, text: &str, offset: usize, explicit: bool, style: Option<ImportStyle>) -> Completions {
    let template = (style == Some(ImportStyle::Kotlin)).then(|| ShortTemplate::at(text, offset)).flatten();
    let Some(template) = template else { return listed(model, text, offset, explicit, style, false) };
    // As if it had its braces, which come with the pick where needed.
    let mut found = listed(model, &template.braced(text), offset + 1, explicit, style, true);
    found.replace = found.replace.start - 1..found.replace.end - 1;
    found.items.retain(|c| c.candidate.kind != CandidateKind::Keyword || EXPRESSION_KEYWORDS.contains(&c.candidate.name.as_str()));
    let braces = template.needs_braces(text);
    for c in &mut found.items {
        c.braces = braces || c.candidate.kind.is_callable() || c.candidate.kind == CandidateKind::Keyword && c.candidate.name != "this";
    }
    found.template = Some(template);
    found
}

/// `in_template`: in a `"$name"`, where what follows a value that isn't
/// known is text.
fn listed(model: &dyn CodeModel, text: &str, offset: usize, explicit: bool, style: Option<ImportStyle>, in_template: bool) -> Completions {
    let ctx = model.context(text, offset);
    let prefix = &text[ctx.prefix.clone()];
    let empty = Completions { replace: ctx.prefix.clone(), ..Completions::default() };
    if ctx.in_comment_or_string || (prefix.is_empty() && !explicit && !ctx.member_access) {
        return empty;
    }
    let kotlin = style == Some(ImportStyle::Kotlin);
    // `{ topic -> }`: before all others (`TrailingLambdaParameterNameWeigher`).
    let lambda = model.lambda_names(text, &ctx);
    let only = lambda.as_ref().is_some_and(|l| l.only);
    let mut names: Vec<Candidate> = lambda.map(|l| l.names).unwrap_or_default();
    names.retain(|c| std::iter::once(&c.name).chain(&c.aliases).any(|n| completion::match_score(prefix, n).is_some()));
    let names = names.into_iter().map(|candidate| Completion { candidate, import: None, braces: false });
    if only {
        return Completions { replace: ctx.prefix.clone(), items: names.collect(), only, template: None };
    }
    // An extension the file sees is picked as it is, others import.
    let extension = |mut c: Candidate| {
        let visible = |import: &String| imports::is_callable_visible(import, ctx.package.as_deref(), &ctx.imports, &ctx.implicit_packages);
        match &c.import {
            Some(import) if !visible(import) => c.scope = Scope::UnimportedExtension,
            _ => c.import = None,
        }
        c
    };
    let candidates: Vec<Candidate> = if ctx.member_access {
        let mut found: Vec<Candidate> = if ctx.receivers.is_empty() {
            // An unknown receiver: any member of that name, once typed.
            if prefix.is_empty() || in_template {
                return empty;
            }
            model.declarations(prefix, LIMIT * 4, &|c| c.owner.is_some())
        } else {
            model.members(&ctx)
        };
        // Any Kotlin value's: `let`, `apply`, `toString()`…, after the type's own.
        if kotlin {
            if !ctx.value_types.is_empty() {
                found.extend(model.extensions(text, &ctx).into_iter().map(extension));
            }
            if !ctx.type_access || !ctx.value_types.is_empty() {
                found.extend(completion::kotlin_any_members(ctx.value_types.first().map(String::as_str)));
            }
        }
        found
    } else {
        let mut all = model.locals(text, offset);
        all.extend(model.file_symbols(text, offset));
        let implicit = model.implicit_members(text, &ctx);
        all.extend(implicit.members.into_iter().map(|c| if c.receiver.is_some() { extension(c) } else { c }).filter(|c| !prefix.is_empty() || c.scope != Scope::UnimportedExtension));
        all.extend(model.keywords().iter().map(|k| Candidate::new(*k, completion::CandidateKind::Keyword, Scope::Keyword)));
        if !prefix.is_empty() {
            // Members of other types need a receiver, and extensions of
            // them do; other top-level ones don't.
            all.extend(model.declarations(prefix, LIMIT * 4, &|c| (c.owner.is_none() || c.kind.is_type()) && !(kotlin && implicit.known && c.flavor.extension)));
        }
        all
    };
    let limit = if ctx.member_access || prefix.is_empty() { MEMBER_LIMIT } else { LIMIT };
    // Describing leaves out what the file can't use (a library's private
    // declarations): until there are enough others.
    let mut rest = completion::rank(prefix, candidates, usize::MAX);
    let mut ranked = Vec::new();
    while ranked.len() < limit && !rest.is_empty() {
        let after = rest.split_off(rest.len().min((limit - ranked.len()).max(32)));
        model.describe(&mut rest);
        ranked.extend(std::mem::replace(&mut rest, after));
    }
    ranked.truncate(limit);
    let ranked = completion::overloads(ranked);
    let others = ranked
        .into_iter()
        .map(|candidate| {
            let import = match (style, &candidate.import) {
                (Some(style), Some(qualified)) if candidate.scope == Scope::UnimportedExtension => Some(imports::import_edit(style, text, qualified)),
                (Some(style), Some(qualified)) if !ctx.member_access && !imports::is_visible(qualified, ctx.package.as_deref(), &ctx.imports, &ctx.implicit_packages) => {
                    Some(imports::import_edit(style, text, qualified))
                }
                _ => None,
            };
            Completion { candidate, import, braces: false }
        });
    Completions { items: names.chain(others).collect(), replace: ctx.prefix.clone(), only, template: None }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::completion::CodeContext;

    struct Model {
        ctx: CodeContext,
    }

    impl CodeModel for Model {
        fn context(&self, _: &str, _: usize) -> CodeContext {
            self.ctx.clone()
        }
        fn locals(&self, _: &str, _: usize) -> Vec<Candidate> {
            vec![Candidate::new("textSize", CandidateKind::Local, Scope::Local)]
        }
        fn file_symbols(&self, _: &str, _: usize) -> Vec<Candidate> {
            vec![Candidate::new("render", CandidateKind::Method, Scope::Member)]
        }
        fn members(&self, ctx: &CodeContext) -> Vec<Candidate> {
            assert_eq!(ctx.receivers, ["TextView"]);
            vec![Candidate::new("setText", CandidateKind::Method, Scope::Library), Candidate::new("getText", CandidateKind::Method, Scope::Library)]
        }
        fn declarations(&self, _: &str, _: usize, _: &dyn Fn(&Candidate) -> bool) -> Vec<Candidate> {
            let mut view = Candidate::new("TextView", CandidateKind::Class, Scope::Library);
            view.import = Some("android.widget.TextView".to_owned());
            vec![view]
        }
        fn keywords(&self) -> &'static [&'static str] {
            &["true", "try", "typealias"]
        }
    }

    #[test]
    fn unqualified_with_import() {
        let text = "package a\n\nfun f() { te }";
        let at = text.find("te }").unwrap() + 2;
        let model = Model { ctx: CodeContext { prefix: at - 2..at, package: Some("a".into()), ..Default::default() } };
        let out = complete(&model, text, at, false, Some(ImportStyle::Kotlin));
        let names: Vec<&str> = out.items.iter().map(|c| c.candidate.name.as_str()).collect();
        assert_eq!(names, ["textSize", "TextView"]);
        assert_eq!(out.items[1].import.as_ref().unwrap().1, "\nimport android.widget.TextView\n");
    }

    #[test]
    fn members_after_dot() {
        let text = "view.";
        let model = Model { ctx: CodeContext { prefix: 5..5, member_access: true, receivers: vec!["TextView".into()], ..Default::default() } };
        let out = complete(&model, text, 5, false, None);
        let names: Vec<&str> = out.items.iter().map(|c| c.candidate.name.as_str()).collect();
        assert_eq!(names, ["getText", "setText"]);
    }

    #[test]
    fn kotlin_values_have_the_scope_functions() {
        let text = "view.le";
        let model = Model { ctx: CodeContext { prefix: 5..7, member_access: true, receivers: vec!["TextView".into()], value_types: vec!["TextView".into()], ..Default::default() } };
        let out = complete(&model, text, 7, false, Some(ImportStyle::Kotlin));
        let names: Vec<&str> = out.items.iter().map(|c| c.candidate.name.as_str()).collect();
        // With a lambda alone first, then with its parentheses.
        assert_eq!(names, ["let", "let"]);
        let shown: Vec<(bool, &str)> = out.items.iter().map(|c| (c.candidate.lambda, c.candidate.tail.as_deref().unwrap())).collect();
        assert_eq!(shown, [(true, " { block: (TextView) -> R } for T in kotlin"), (false, "(block: (TextView) -> R) for T in kotlin")]);
        // After the type's own members; none through a type's name.
        let model = Model { ctx: CodeContext { prefix: 5..5, member_access: true, receivers: vec!["TextView".into()], ..Default::default() } };
        let out = complete(&model, "view.", 5, false, Some(ImportStyle::Kotlin));
        let names: Vec<&str> = out.items.iter().map(|c| c.candidate.name.as_str()).collect();
        assert_eq!(&names[..6], ["equals", "getText", "hashCode", "setText", "toString", "also"]);
        let model = Model { ctx: CodeContext { prefix: 5..5, member_access: true, type_access: true, receivers: vec!["TextView".into()], ..Default::default() } };
        assert_eq!(complete(&model, "View.", 5, false, Some(ImportStyle::Kotlin)).items.len(), 2);
    }

    #[test]
    fn nothing_in_comments_or_before_typing() {
        let model = Model { ctx: CodeContext { prefix: 3..5, in_comment_or_string: true, ..Default::default() } };
        assert!(complete(&model, "// te", 5, true, None).items.is_empty());
        let model = Model { ctx: CodeContext { prefix: 0..0, ..Default::default() } };
        assert!(complete(&model, "", 0, false, None).items.is_empty());
    }
}
