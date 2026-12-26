//! Basic completion in a KDoc or Javadoc comment: tags, the parameters they
//! are about, and references to classes and members, as they are written
//! there: qualified when the file doesn't import them, a Java method with
//! its parameters' types.

use std::ops::Range;

use super::complete_code::{LIMIT, MEMBER_LIMIT, described};
use crate::domain::completion::{self, Candidate, CandidateKind, CodeContext, CodeModel, DocPlace, Scope};
use crate::domain::imports::{self, ImportStyle};

/// The popup's content.
#[derive(Debug, Default)]
pub struct DocCompletions {
    /// What is typed of the names listed.
    pub typed: Range<usize>,
    pub items: Vec<DocItem>,
}

#[derive(Debug)]
pub struct DocItem {
    pub candidate: Candidate,
    /// What the pick replaces, and with what.
    pub range: Range<usize>,
    pub text: String,
    /// Where the caret goes in that; at its end when none.
    pub caret: Option<usize>,
    /// The parameters' types in it, which are selected after the pick.
    pub parameters: Option<Range<usize>>,
}

/// `erased`: a Java method's parameter types from its tail. `helper`: what
/// the function around a reference's code is called. None when the caret
/// is not at a place where a doc comment has names.
pub fn complete(model: &dyn CodeModel, text: &str, offset: usize, explicit: bool, style: ImportStyle, erased: &dyn Fn(&str) -> Vec<String>, helper: &str) -> Option<DocCompletions> {
    let place = model.doc_place(text, offset, explicit)?;
    let next = text[offset..].chars().next();
    Some(match place {
        DocPlace::Tags { replace, tags } => {
            let typed = &text[replace.clone()];
            let mut found: Vec<(i32, DocItem)> = tags
                .into_iter()
                .filter_map(|tag| {
                    let score = completion::match_score(typed, &tag.name)?;
                    // The space there is stepped over, after a `{@link` not.
                    let end = offset + usize::from(tag.space && next == Some(' ') && !text[..replace.start].ends_with("{@"));
                    let written = if tag.space { format!("{} ", tag.name) } else { tag.name.clone() };
                    // Drawn without an icon.
                    let candidate = Candidate::new(tag.name, CandidateKind::LambdaParameters, Scope::Local);
                    Some((score, DocItem { candidate, range: replace.start..end, text: written, caret: None, parameters: None }))
                })
                .collect();
            // In their order: `param`, `param count`.
            found.sort_by_key(|(score, _)| -(score / 500));
            DocCompletions { typed: replace, items: found.into_iter().map(|(_, item)| item).collect() }
        }
        DocPlace::Parameters { replace, names } => {
            let typed = &text[replace.clone()];
            let items = names.into_iter().filter(|c| completion::match_score(typed, &c.name).is_some()).map(|c| DocItem { range: replace.clone(), text: c.name.clone(), candidate: c, caret: None, parameters: None });
            DocCompletions { items: items.collect(), typed: replace }
        }
        DocPlace::Reference { replace, start, codes, qualifier, types, exceptions, parameters, link } => {
            let kotlin = style == ImportStyle::Kotlin;
            let typed = &text[replace.clone()];
            let mut candidates: Vec<Candidate> = Vec::new();
            let mut seen = CodeContext::default();
            for code in &codes {
                let ctx = CodeContext { classes: None, inherited: None, as_declared: true, ..model.context(&code.text, code.caret) };
                if !ctx.member_access {
                    candidates.extend(unqualified(model, &code.text, code.caret, typed, &ctx, kotlin));
                } else if !ctx.receivers.is_empty() {
                    candidates.extend(model.members(&CodeContext { type_access: false, ..ctx.clone() }));
                    candidates.extend(model.members(&CodeContext { type_access: true, ..ctx.clone() }));
                } else if let Some(package) = qualifier.as_deref().filter(|_| !typed.is_empty()) {
                    let there = |c: &Candidate| c.import.as_deref().and_then(|i| i.rsplit_once('.')).is_some_and(|(p, _)| p == package);
                    candidates.extend(model.declarations(typed, LIMIT * 4, &there));
                }
                seen = ctx;
            }
            candidates.retain(|c| c.name != helper && c.kind != CandidateKind::Keyword && (!types || c.kind.is_type()) && !(kotlin && c.scope == Scope::AnyValue) && !parameters.iter().any(|p| p.name == c.name));
            candidates.extend(parameters);
            let limit = if codes.iter().any(|_| qualifier.is_some()) || typed.is_empty() { MEMBER_LIMIT } else { LIMIT };
            let mut ranked = described(model, typed, candidates, limit, !kotlin);
            ranked.iter_mut().for_each(|c| c.trailing = None);
            let mut ranked = completion::overloads(ranked);
            if exceptions {
                ranked.sort_by_key(|c| !model.is_exception(&c.name));
            }
            // The `{@link` it is in.
            let inline = link || text[..start].trim_end().rsplit(char::is_whitespace).next().is_some_and(|word| word.contains("{@"));
            let items = ranked.into_iter().map(|c| {
                let name = if qualifier.is_some() { c.name.clone() } else { as_seen(model, &c, &seen) };
                let mut item = DocItem { range: replace.clone(), text: name, caret: None, parameters: None, candidate: c };
                if !kotlin && item.candidate.kind.is_callable() {
                    let list: Vec<String> = erased(item.candidate.tail.as_deref().unwrap_or_default()).into_iter().map(|ty| qualified(model, ty, &seen)).collect();
                    let from = item.text.len();
                    item.text.push_str(&format!("({})", list.join(", ")));
                    item.parameters = (!list.is_empty()).then_some(from..item.text.len());
                    match (inline, next) {
                        _ if link => {}
                        // The caret goes past the one there.
                        (true, Some('}')) => {
                            item.text.push('}');
                            item.range.end += 1;
                        }
                        (true, _) => item.text.push_str("} "),
                        (false, Some(' ')) => {}
                        (false, _) => item.text.push(' '),
                    }
                }
                if link {
                    let before = format!("{{@link {}", &text[start..replace.start]);
                    item.parameters = item.parameters.map(|r| r.start + before.len()..r.end + before.len());
                    item.range.start = start;
                    // Past the `}` after a field, else in it, to go on with `#`.
                    item.caret = (item.candidate.kind.is_type()).then_some(before.len() + item.text.len());
                    item.text = format!("{before}{}}}", item.text);
                }
                item
            });
            DocCompletions { items: items.collect(), typed: replace }
        }
    })
}

/// What a name alone can mean there.
fn unqualified(model: &dyn CodeModel, code: &str, caret: usize, typed: &str, ctx: &CodeContext, kotlin: bool) -> Vec<Candidate> {
    let mut all = model.file_symbols(code, caret);
    if kotlin {
        all.extend(model.implicit_members(code, ctx).members);
    }
    if !typed.is_empty() {
        all.extend(model.declarations(typed, LIMIT * 4, &|c| c.owner.is_none() || c.kind.is_type()));
    }
    all
}

/// The candidate's name for a file of `ctx`: qualified unless it sees it.
fn as_seen(model: &dyn CodeModel, c: &Candidate, ctx: &CodeContext) -> String {
    let elsewhere = matches!(c.scope, Scope::Project | Scope::Library | Scope::Extension | Scope::BaseExtension | Scope::ThisExtension | Scope::BaseThisExtension | Scope::UnimportedExtension);
    let known = if c.kind.is_type() { model.qualified_type(c) } else { c.import.clone() };
    let Some(whole) = known.filter(|_| elsewhere) else { return c.name.clone() };
    let hidden = |whole: &str, name: &str| ctx.imports.iter().any(|i| i != whole && i.rsplit('.').next() == Some(name));
    let sees = |whole: &str| imports::is_callable_visible(whole, ctx.package.as_deref(), &ctx.imports, &ctx.implicit_packages) && !hidden(whole, whole.rsplit('.').next().unwrap_or(whole));
    if sees(&whole) {
        return c.name.clone();
    }
    // `Map.Entry`, by `Map`.
    match whole.rsplit_once('.') {
        Some((outer, name)) if c.owner.is_some() && sees(outer) => format!("{}.{name}", outer.rsplit('.').next().unwrap_or(outer)),
        _ => whole,
    }
}

/// A parameter's type, `String[]`, qualified unless the file sees it.
fn qualified(model: &dyn CodeModel, ty: String, ctx: &CodeContext) -> String {
    let name = &ty[..ty.find(['.', '[']).unwrap_or(ty.len())];
    if !name.starts_with(char::is_uppercase) || imports::is_implicit_type(ImportStyle::Java, name) {
        return ty;
    }
    match model.unseen_type(name, ctx) {
        Some(whole) => whole + &ty[name.len()..],
        None => ty,
    }
}
