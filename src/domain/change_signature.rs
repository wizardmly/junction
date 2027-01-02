//! Change Signature (Ctrl+F6) as IntelliJ does it for Kotlin and Java
//! functions: a new name and return type, the parameters renamed, retyped,
//! reordered, removed or added (with the value the calls pass); the
//! declaration, the parameters' uses in the body and every call follow.
//! The analysis is `index::change_signature`.

use super::keep_comments::{join_items, line_comment_at_end, Comments};
use std::ops::Range;

use crate::domain::imports::ImportStyle;
use crate::domain::introduce_parameter::{CallSite, Edit};

/// A parameter as declared.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Param {
    pub name: String,
    pub ty: String,
    /// Its modifiers and annotations (`vararg`, `final`, `@NonNull`).
    pub prefix: String,
    /// Kotlin's default value, without the `=`.
    pub default: Option<String>,
    /// The parameter's text in the list.
    pub text: String,
    /// Its uses in the body.
    pub uses: Vec<Range<usize>>,
    /// Its names in Kotlin's doc comments, `[name]` and `@param name`.
    pub docs: Vec<Range<usize>>,
    /// A Kotlin constructor's `val` / `var` parameter: also a property.
    pub property: bool,
    /// Its name in the declaration.
    pub name_range: Range<usize>,
    /// Those around it in the list.
    pub comments: Comments,
}

/// The function as the analysis found it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Signature {
    pub name: String,
    pub name_range: Range<usize>,
    pub params: Vec<Param>,
    /// Between the parentheses of the parameter list.
    pub params_range: Range<usize>,
    /// The return type as written: Kotlin's after `:`, Java's before the
    /// name; empty for Kotlin's none.
    pub return_type: String,
    /// Kotlin: from the `)` to the type's end when written, else the `)`'s
    /// end (where `: Type` goes). Java: the type.
    pub return_range: Range<usize>,
    /// A constructor: no name or return type to change.
    pub constructor: bool,
    /// The visibility modifier as written; empty for none (Kotlin's public,
    /// Java's package-private).
    pub visibility: String,
    /// The modifier's range, or where one goes; none when it can't change
    /// here (Kotlin's primary constructor).
    pub visibility_range: Option<Range<usize>>,
    /// Where the declaration starts (its annotations included) and its body
    /// (`{` or Kotlin's `=`) starts; none without a body, or for Kotlin's
    /// primary constructor: no delegate then.
    pub decl_start: usize,
    pub body_start: Option<usize>,
    /// Java's `throws` list, and the clause's range (or, without one, the
    /// end of the parameter list, where one goes).
    pub throws: Vec<String>,
    pub throws_range: Range<usize>,
    /// The doc comment of the function.
    pub doc: Option<Range<usize>>,
}

/// The visibilities the dialog offers, IntelliJ's order; the first of
/// Kotlin's and the third of Java's are written as nothing.
pub fn visibilities(style: ImportStyle) -> &'static [&'static str] {
    match style {
        ImportStyle::Kotlin => &["public", "internal", "protected", "private"],
        ImportStyle::Java => &["public", "protected", "package-private", "private"],
    }
}

/// The keyword written for a visibility.
fn visibility_keyword(style: ImportStyle, visibility: &str) -> &str {
    match (style, visibility) {
        (ImportStyle::Kotlin, "public") | (ImportStyle::Java, "package-private") => "",
        (_, v) => v,
    }
}

/// A declaration's visibility as the dialog names it.
pub fn visibility_name(style: ImportStyle, written: &str) -> &str {
    match (style, written) {
        (ImportStyle::Kotlin, "") => "public",
        (ImportStyle::Java, "") => "package-private",
        (_, v) => v,
    }
}

/// A parameter of the new signature.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewParam {
    /// Which parameter it was; none for an added one.
    pub old: Option<usize>,
    pub name: String,
    pub ty: String,
    /// An added parameter's value at the calls.
    pub value: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SignatureRequest {
    pub name: String,
    pub return_type: String,
    pub params: Vec<NewParam>,
    /// The new visibility, as [`visibilities`] names it; none keeps it.
    pub visibility: Option<String>,
    /// IntelliJ's "Delegate via overloading method": the old signature
    /// stays, calling the new one, and the calls are left alone.
    pub delegate: bool,
    /// Java's new `throws` list; none keeps it.
    pub throws: Option<Vec<String>>,
}

impl SignatureRequest {
    /// The signature unchanged.
    #[cfg(test)]
    pub fn of(signature: &Signature) -> Self {
        Self {
            name: signature.name.clone(),
            return_type: signature.return_type.clone(),
            params: signature.params.iter().enumerate().map(|(i, p)| NewParam { old: Some(i), name: p.name.clone(), ty: p.ty.clone(), value: String::new() }).collect(),
            visibility: None,
            delegate: false,
            throws: None,
        }
    }
}

fn lang_of(style: ImportStyle) -> &'static str {
    if style == ImportStyle::Java { "java" } else { "kt" }
}

pub fn check(style: ImportStyle, signature: &Signature, request: &SignatureRequest) -> Result<(), String> {
    if !signature.constructor {
        crate::domain::rename::check_name(lang_of(style), &request.name)?;
    }
    // A property is used beyond the constructor: Rename / Safe Delete handle it.
    for (i, old) in signature.params.iter().enumerate().filter(|(_, p)| p.property) {
        match request.params.iter().find(|p| p.old == Some(i)) {
            None => return Err(format!("Property '{}' can't be removed here; use Safe Delete", old.name)),
            Some(p) if p.name != old.name => return Err(format!("Property '{}' can't be renamed here; use Rename (Shift+F6)", old.name)),
            _ => {}
        }
    }
    for (i, p) in request.params.iter().enumerate() {
        crate::domain::rename::check_name(lang_of(style), &p.name).map_err(|e| format!("Parameter {}: {e}", i + 1))?;
        if request.params[..i].iter().any(|q| q.name == p.name) {
            return Err(format!("Duplicated parameter name: {}", p.name));
        }
        if p.ty.trim().is_empty() {
            return Err(format!("Specify the type of parameter '{}'", p.name));
        }
        if p.old.is_none() && p.value.trim().is_empty() {
            return Err(format!("Specify the default value of parameter '{}' for the calls", p.name));
        }
    }
    if style == ImportStyle::Java && !signature.constructor && request.return_type.trim().is_empty() {
        return Err("Specify the return type".into());
    }
    Ok(())
}

fn render_param(style: ImportStyle, old: Option<&Param>, p: &NewParam) -> String {
    if let Some(o) = old.filter(|o| o.name == p.name && o.ty == p.ty.trim()) {
        return o.text.clone();
    }
    let prefix = old.map(|o| o.prefix.as_str()).unwrap_or("");
    let ty = p.ty.trim();
    match style {
        ImportStyle::Java => format!("{prefix}{ty} {}", p.name),
        ImportStyle::Kotlin => {
            let default = old.and_then(|o| o.default.as_ref()).map(|d| format!(" = {d}")).unwrap_or_default();
            format!("{prefix}{}: {ty}{default}", p.name)
        }
    }
}

/// The declaration's text: what `(…)` holds (one line, or one per line
/// when it was so, with `(` and `)` sharing a line as they did);
/// `own_indent` is the declaration line's.
pub fn parameter_list(style: ImportStyle, signature: &Signature, request: &SignatureRequest, original: &str, own_indent: &str) -> String {
    let rendered: Vec<String> = request.params.iter().map(|p| render_param(style, p.old.and_then(|i| signature.params.get(i)), p)).collect();
    let comments: Vec<Comments> = request.params.iter().map(|p| p.old.and_then(|i| signature.params.get(i)).map(|old| old.comments.clone()).unwrap_or_default()).collect();
    let commented = comments.iter().any(|c| *c != Comments::default());
    // Kept on separate lines when they were.
    if original.contains('\n') && !rendered.is_empty() {
        let indent = original.lines().nth(1).map(|l| l.len() - l.trim_start().len()).unwrap_or(4);
        let close_line = original.rsplit('\n').next().filter(|l| l.trim().is_empty());
        let close = close_line.unwrap_or(own_indent);
        let pad = " ".repeat(indent);
        // A comment after the last `,` is not part of what ends the list.
        let trailing = original.trim_end().ends_with(',') || signature.params.last().is_some_and(|p| original.rfind(&p.text).is_some_and(|at| original[at + p.text.len()..].trim_start().starts_with(',')));
        let items: Vec<(String, Comments)> = rendered.into_iter().zip(comments).collect();
        let mut out = join_items(&items, Some((&pad, close)), trailing, "");
        if !original.trim_start_matches([' ', '\t', '\r']).starts_with('\n') {
            out = out.strip_prefix(&format!("\n{pad}")).map(str::to_owned).unwrap_or(out);
        }
        // `)` stays after the last parameter, unless a `// …` is there.
        if close_line.is_none()
            && let Some(inside) = out.strip_suffix(&format!("\n{close}"))
            && line_comment_at_end(inside).is_none()
        {
            out = inside.to_owned();
        }
        return out;
    }
    if commented {
        return join_items(&rendered.into_iter().zip(comments).collect::<Vec<_>>(), None, false, "");
    }
    rendered.join(", ")
}

/// A call's new arguments, each rendered (named when it must be), and
/// whether the last one is the old last parameter (a trailing lambda can
/// stay); none when the call can't be rewritten.
fn argument_list(style: ImportStyle, signature: &Signature, request: &SignatureRequest, call: &CallSite) -> Option<(Vec<(String, Comments)>, bool)> {
    let kotlin = style == ImportStyle::Kotlin;
    let names: Vec<String> = signature.params.iter().map(|p| p.name.clone()).collect();
    let mut named = false;
    let mut out = Vec::new();
    for (ix, p) in request.params.iter().enumerate() {
        let value = match p.old {
            Some(i) => match call.value_for(&names, i) {
                Some(v) => v.to_owned(),
                // Left to its default: the ones after are named.
                None if kotlin => {
                    named = true;
                    continue;
                }
                None => return None,
            },
            None => p.value.trim().to_owned(),
        };
        // Kotlin: once the order differs from the call's, names keep it right.
        if kotlin && !named {
            let was_named = p.old.is_some_and(|i| call.args.iter().any(|(n, _)| n.as_deref() == Some(signature.params[i].name.as_str())));
            let moved = p.old.is_some_and(|i| i != ix);
            named = was_named || (moved && call.args.iter().any(|(n, _)| n.is_some()));
        }
        let comments = p.old.and_then(|i| call.comments_for(&names, i)).cloned().unwrap_or_default();
        out.push((if named { format!("{} = {value}", p.name) } else { value }, comments));
    }
    let last_kept = signature.params.len().checked_sub(1).is_some_and(|last| request.params.last().is_some_and(|p| p.old == Some(last)));
    Some((out, last_kept))
}

/// A call's new argument list (between the parentheses); none when the
/// call can't be rewritten.
#[cfg(test)]
pub fn call_arguments(style: ImportStyle, signature: &Signature, request: &SignatureRequest, call: &CallSite) -> Option<String> {
    argument_list(style, signature, request, call).map(|(args, _)| join_items(&args, None, false, &call.indent))
}

/// The request for an override of the function (`other`): the same
/// changes, but what the request leaves as it was (a parameter's name or
/// type, the return type) stays as the override has it.
pub fn override_request(signature: &Signature, other: &Signature, request: &SignatureRequest) -> SignatureRequest {
    let params = request
        .params
        .iter()
        .map(|p| match p.old.and_then(|i| Some((signature.params.get(i)?, other.params.get(i)?))) {
            Some((base, theirs)) => NewParam {
                old: p.old,
                name: if p.name == base.name { theirs.name.clone() } else { p.name.clone() },
                ty: if p.ty.trim() == base.ty { theirs.ty.clone() } else { p.ty.clone() },
                value: p.value.clone(),
            },
            None => p.clone(),
        })
        .collect();
    let return_type = if request.return_type.trim() == signature.return_type { other.return_type.clone() } else { request.return_type.clone() };
    // An override keeps its own visibility.
    SignatureRequest { name: request.name.clone(), return_type, params, visibility: None, delegate: false, throws: None }
}

/// The edits in the function's file: the declaration, the parameters'
/// uses, and its calls there.
pub fn edits(style: ImportStyle, text: &str, signature: &Signature, calls: &[CallSite], request: &SignatureRequest) -> Result<Vec<Edit>, String> {
    check(style, signature, request)?;
    let mut out: Vec<Edit> = Vec::new();
    if let (Some(visibility), Some(range)) = (&request.visibility, &signature.visibility_range) {
        let keyword = visibility_keyword(style, visibility);
        if keyword != signature.visibility {
            match (signature.visibility.is_empty(), keyword.is_empty()) {
                (true, _) => out.push((range.start..range.start, format!("{keyword} "))),
                // Removed with the space after it.
                (false, true) => out.push((range.start..text[range.end..].find(|c: char| !c.is_whitespace()).map_or(range.end, |n| range.end + n), String::new())),
                (false, false) => out.push((range.clone(), keyword.to_owned())),
            }
        }
    }
    if !signature.constructor && request.name != signature.name {
        out.push((signature.name_range.clone(), request.name.clone()));
    }
    let original = &text[signature.params_range.clone()];
    let line = text[..signature.params_range.start].rsplit('\n').next().unwrap_or_default();
    let own_indent = &line[..line.len() - line.trim_start().len()];
    out.push((signature.params_range.clone(), parameter_list(style, signature, request, original, own_indent)));
    // The return type.
    let ty = request.return_type.trim();
    if !signature.constructor && ty != signature.return_type {
        match style {
            ImportStyle::Java => out.push((signature.return_range.clone(), ty.to_owned())),
            ImportStyle::Kotlin if ty.is_empty() => out.push((signature.return_range.clone(), String::new())),
            ImportStyle::Kotlin if signature.return_type.is_empty() => out.push((signature.return_range.clone(), format!(": {ty}"))),
            ImportStyle::Kotlin => out.push((signature.return_range.clone(), format!(": {ty}"))),
        }
    }
    // Renamed parameters' uses, those of the doc comment aside.
    let in_doc = |r: &Range<usize>| signature.doc.as_ref().is_some_and(|d| d.start <= r.start && r.end <= d.end);
    let mut named: Vec<(Range<usize>, &str)> = Vec::new();
    for p in &request.params {
        let Some(old) = p.old.and_then(|i| signature.params.get(i)) else { continue };
        if old.name != p.name {
            out.extend(old.uses.iter().chain(old.docs.iter().filter(|r| !in_doc(r))).map(|r| (r.clone(), p.name.clone())));
            named.extend(old.docs.iter().filter(|r| in_doc(r)).map(|r| (r.clone(), p.name.as_str())));
        }
    }
    out.extend(calls.iter().flat_map(|c| call_edits(style, signature, request, c)));
    // Java's `throws`.
    if let Some(throws) = request.throws.as_ref().filter(|t| style == ImportStyle::Java && **t != signature.throws) {
        let range = signature.throws_range.clone();
        let clause = format!("throws {}", throws.join(", "));
        match (signature.throws.is_empty(), throws.is_empty()) {
            (true, _) => out.push((range.end..range.end, format!(" {clause}"))),
            // Removed with the space before it.
            (false, true) => out.push((text[..range.start].trim_end().len()..range.end, String::new())),
            (false, false) => out.push((range, clause)),
        }
    }
    // The doc comment as it is to be.
    let doc = signature.doc.clone().map(|range| {
        let new = match style {
            ImportStyle::Java => javadoc(&text[range.clone()], signature, request),
            ImportStyle::Kotlin => {
                let mut new = text[range.clone()].to_owned();
                named.sort_by_key(|(r, _)| std::cmp::Reverse(r.start));
                for (r, name) in &named {
                    new.replace_range(r.start - range.start..r.end - range.start, name);
                }
                new
            }
        };
        (range, new)
    });
    // Last: inserted where a new visibility may also go, it must come first.
    if let Some(mut delegate) = delegate(style, text, signature, request) {
        // The old comment stays with the old signature, above the
        // delegate; the new declaration gets its own.
        if let Some((_, new)) = &doc {
            let indent = &text[text[..signature.decl_start].rfind('\n').map_or(0, |i| i + 1)..signature.decl_start];
            delegate = format!("{delegate}{new}\n{indent}");
        }
        out.push((signature.decl_start..signature.decl_start, delegate));
    } else if let Some((range, new)) = doc.filter(|(range, new)| text[range.clone()] != *new) {
        out.push((range, new));
    }
    Ok(out)
}

/// One tag of a doc comment: its lines, and for a `@param` what it is about
/// and says.
struct Tag<'a> {
    lines: Range<usize>,
    name: &'a str,
    says: Vec<&'a str>,
}

/// What a line of a doc comment says, without the indent and the `*`.
fn said(line: &str) -> &str {
    line.trim_start().trim_start_matches('*').trim()
}

/// Java's doc comment after the change, its tags as
/// `CommonJavaRefactoringUtil.fixJavadocsForParams` puts them: the `@param`s
/// in the new order, a renamed parameter keeping what is said of it, a
/// removed one's gone, an added one's empty; `@return` gone with a return
/// type of `void`, there with a new one.
fn javadoc(doc: &str, signature: &Signature, request: &SignatureRequest) -> String {
    let mut lines: Vec<String> = doc.split('\n').map(str::to_owned).collect();
    let all: Vec<&str> = doc.split('\n').collect();
    // With the closing `*/` not on its own line, it is left as written.
    if lines.len() < 2 || all.last().is_none_or(|l| l.trim() != "*/") {
        return doc.to_owned();
    }
    let body = 1..all.len() - 1;
    let tags: Vec<Tag> = body
        .clone()
        .filter(|&i| said(all[i]).starts_with('@'))
        .map(|i| {
            let end = (i + 1..body.end).find(|&j| said(all[j]).is_empty() || said(all[j]).starts_with('@')).unwrap_or(body.end);
            let rest = said(all[i]).split_once(char::is_whitespace).map_or("", |(_, rest)| rest.trim_start());
            let (name, first) = rest.split_once(char::is_whitespace).map_or((rest, ""), |(name, says)| (name, says.trim()));
            let says = std::iter::once(first).chain(all[i + 1..end].iter().map(|l| said(l))).filter(|l| !l.is_empty()).collect();
            Tag { lines: i..end, name, says }
        })
        .collect();
    let is = |tag: &Tag, kind: &str| said(all[tag.lines.start]).split_whitespace().next() == Some(kind);
    let params: Vec<&Tag> = tags.iter().filter(|t| is(t, "@param")).collect();
    let prefix = |tag: &Tag| all[tag.lines.start].split('@').next().unwrap_or(" * ").to_owned();
    // What replaces which lines.
    let mut changes: Vec<(Range<usize>, Vec<String>)> = Vec::new();

    let old = &signature.params;
    let moved = request.params.len() != old.len() || request.params.iter().enumerate().any(|(i, p)| p.old != Some(i) || p.name != old[i].name);
    if moved && !params.is_empty() {
        let mut used = vec![false; params.len()];
        // Each new parameter's tag; a parameter without one gets one only
        // when it is new, or changed where it is.
        let mut each: Vec<Option<(&str, Vec<&str>)>> = Vec::new();
        for (i, p) in request.params.iter().enumerate() {
            let was = p.old.and_then(|o| old.get(o));
            let tag = params.iter().position(|t| t.name == p.name).or_else(|| params.iter().position(|t| was.is_some_and(|w| w.name == t.name)));
            let changed = was.is_none_or(|w| p.old == Some(i) && (w.name != p.name || w.ty != p.ty));
            match tag {
                Some(t) => {
                    used[t] = true;
                    each.push(Some((p.name.as_str(), params[t].says.clone())));
                }
                None if changed => each.push(Some((p.name.as_str(), Vec::new()))),
                None => {}
            }
        }
        // Those about something else (`<T>`) go first.
        let others = params.iter().zip(&used).filter(|(t, used)| !**used && !old.iter().any(|p| p.name == t.name)).map(|(t, _)| Some((t.name, t.says.clone())));
        let new: Vec<(&str, Vec<&str>)> = others.chain(each).flatten().collect();
        // Descriptions aligned, as the formatter leaves them.
        let width = new.iter().map(|(name, _)| name.chars().count()).max().unwrap_or(0);
        let start = prefix(params[0]);
        let mut written = Vec::new();
        for (name, says) in &new {
            match says.split_first() {
                None => written.push(format!("{start}@param {name}")),
                Some((first, more)) => {
                    written.push(format!("{start}@param {name:width$} {first}"));
                    written.extend(more.iter().map(|line| format!("{start}{:column$}{line}", "", column = "@param ".len() + width + 1)));
                }
            }
        }
        changes.push((params[0].lines.clone(), written));
        changes.extend(params[1..].iter().map(|t| (t.lines.clone(), Vec::new())));
    }

    let ty = request.return_type.trim();
    if !signature.constructor && ty != signature.return_type {
        let returns = tags.iter().find(|t| is(t, "@return"));
        match returns {
            Some(tag) if ty == "void" => changes.push((tag.lines.clone(), Vec::new())),
            None if signature.return_type == "void" => {
                let start = tags.last().map(prefix).unwrap_or_else(|| all[all.len() - 1].replace("*/", "* "));
                changes.push((body.end..body.end, vec![format!("{start}@return")]));
            }
            _ => {}
        }
    }
    // From the end, so the lines before stay where they are.
    changes.sort_by_key(|(range, _)| (range.start, range.end));
    for (range, written) in changes.into_iter().rev() {
        lines.splice(range, written);
    }
    lines.join("\n")
}

/// The old declaration calling the new one, and the line break and
/// indent before the new one; none unless asked for and possible.
fn delegate(style: ImportStyle, text: &str, signature: &Signature, request: &SignatureRequest) -> Option<String> {
    let body = signature.body_start.filter(|_| request.delegate)?;
    let header = text[signature.decl_start..body].trim_end();
    let line = text[..signature.decl_start].rfind('\n').map_or(0, |i| i + 1);
    let indent = &text[line..signature.decl_start];
    let args: Vec<String> = request
        .params
        .iter()
        .map(|p| match p.old.and_then(|i| signature.params.get(i)) {
            Some(old) => old.name.clone(),
            None => p.value.trim().to_owned(),
        })
        .collect();
    let call = format!("{}({})", if signature.constructor { "this" } else { request.name.as_str() }, args.join(", "));
    let declaration = match style {
        ImportStyle::Kotlin if signature.constructor => format!("{header} : {call}"),
        ImportStyle::Kotlin => format!("{header} = {call}"),
        ImportStyle::Java if signature.constructor || signature.return_type == "void" => format!("{header} {{\n{indent}    {call};\n{indent}}}"),
        ImportStyle::Java => format!("{header} {{\n{indent}    return {call};\n{indent}}}"),
    };
    Some(format!("{declaration}\n\n{indent}"))
}

/// A call's edits: its name and arguments.
pub fn call_edits(style: ImportStyle, signature: &Signature, request: &SignatureRequest, call: &CallSite) -> Vec<Edit> {
    let mut out = Vec::new();
    // The calls keep calling the old signature, now the delegate.
    if request.delegate && signature.body_start.is_some() {
        return out;
    }
    if !signature.constructor && request.name != signature.name && !call.name_range.is_empty() {
        out.push((call.name_range.clone(), request.name.clone()));
    }
    // A reference has no arguments to change.
    if call.reference {
        return out;
    }
    let Some((mut args, last_kept)) = argument_list(style, signature, request, call) else { return out };
    let joined = |args: &[(String, Comments)]| join_items(args, None, false, &call.indent);
    match &call.lambda {
        None => out.push((call.args_open + 1..call.args_close, joined(&args))),
        // Still the last parameter: the lambda stays outside the parentheses.
        Some(lambda) if last_kept => {
            args.pop();
            let inside = joined(&args);
            if call.has_parens() {
                out.push((call.args_open + 1..call.args_close, inside));
            } else if !inside.is_empty() {
                out.push((call.args_open..call.args_open, format!("({inside})")));
            }
        }
        // Moved or removed: it goes inside the parentheses, as an argument.
        Some(lambda) => out.push((call.args_open..lambda.end, format!("({})", joined(&args)))),
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::introduce_parameter::apply;

    fn kotlin() -> (String, Signature) {
        let text = "fun total(price: Double, count: Int = 1): Double {\n    return price * count\n}\n".to_owned();
        let p = |name: &str, ty: &str, default: Option<&str>, text: &str, uses: Vec<Range<usize>>| Param { name: name.into(), ty: ty.into(), prefix: String::new(), default: default.map(Into::into), text: text.into(), uses, docs: Vec::new(), property: false, name_range: 0..0, comments: Default::default() };
        let price = text.find("price *").unwrap();
        let count = text.find("count\n").unwrap();
        let open = text.find('(').unwrap();
        let close = text.find(')').unwrap();
        let ret = text.find(": Double {").unwrap();
        let signature = Signature {
            name: "total".into(),
            name_range: 4..9,
            params: vec![p("price", "Double", None, "price: Double", vec![price..price + 5]), p("count", "Int", Some("1"), "count: Int = 1", vec![count..count + 5])],
            params_range: open + 1..close,
            return_type: "Double".into(),
            return_range: close + 1..ret + 8,
            constructor: false,
            ..Default::default()
        };
        (text, signature)
    }

    #[test]
    fn overrides_keep_their_own_names() {
        let (_, base) = kotlin();
        let mut other = base.clone();
        other.params[0].name = "p".into();
        other.return_type = "Double".into();
        let mut request = SignatureRequest::of(&base);
        request.name = "sum".into();
        request.params[1].name = "n".into();
        request.params.push(NewParam { old: None, name: "tax".into(), ty: "Double".into(), value: "0.0".into() });
        let theirs = override_request(&base, &other, &request);
        assert_eq!(theirs.name, "sum");
        assert_eq!(theirs.params.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["p", "n", "tax"]);
    }

    #[test]
    fn changes_a_kotlin_signature() {
        let (text, s) = kotlin();
        let mut request = SignatureRequest::of(&s);
        request.name = "sum".into();
        request.params.swap(0, 1);
        request.params[1].name = "amount".into();
        request.params.push(NewParam { old: None, name: "tax".into(), ty: "Double".into(), value: "0.2".into() });
        let calls = [
            CallSite { name_range: 0..5, args_open: 5, args_close: 14, args: vec![(None, "2.0".into()), (None, "3".into())], receiver: None, ..Default::default() },
            CallSite { name_range: 0..5, args_open: 5, args_close: 10, args: vec![(None, "4.0".into())], receiver: None, ..Default::default() },
        ];
        let out = apply(&text, edits(ImportStyle::Kotlin, &text, &s, &[], &request).unwrap());
        assert_eq!(out, "fun sum(count: Int = 1, amount: Double, tax: Double): Double {\n    return amount * count\n}\n");
        // Positional calls follow the order; one that left `count` to its default names the rest.
        assert_eq!(call_arguments(ImportStyle::Kotlin, &s, &request, &calls[0]).as_deref(), Some("3, 2.0, 0.2"));
        assert_eq!(call_arguments(ImportStyle::Kotlin, &s, &request, &calls[1]).as_deref(), Some("amount = 4.0, tax = 0.2"));
        // The return type goes, then comes back.
        request.return_type = String::new();
        let out = apply(&text, edits(ImportStyle::Kotlin, &text, &s, &[], &request).unwrap());
        assert!(out.starts_with("fun sum(count: Int = 1, amount: Double, tax: Double) {"), "{out}");
        request.params[2].value.clear();
        assert!(check(ImportStyle::Kotlin, &s, &request).unwrap_err().contains("default value"));
    }

    #[test]
    fn changes_a_java_signature() {
        let text = "int total(int price, int count) { return price * count; }";
        let s = Signature {
            name: "total".into(),
            name_range: 4..9,
            params: vec![
                Param { name: "price".into(), ty: "int".into(), text: "int price".into(), ..Default::default() },
                Param { name: "count".into(), ty: "int".into(), text: "int count".into(), ..Default::default() },
            ],
            params_range: 10..30,
            return_type: "int".into(),
            return_range: 0..3,
            constructor: false,
            ..Default::default()
        };
        let mut request = SignatureRequest::of(&s);
        request.params.remove(1);
        request.params[0].ty = "long".into();
        request.return_type = "long".into();
        let out = apply(text, edits(ImportStyle::Java, text, &s, &[], &request).unwrap());
        assert_eq!(out, "long total(long price) { return price * count; }");
        let call = CallSite { name_range: 0..5, args_open: 5, args_close: 11, args: vec![(None, "1".into()), (None, "2".into())], receiver: None, ..Default::default() };
        assert_eq!(call_arguments(ImportStyle::Java, &s, &request, &call).as_deref(), Some("1"));
    }

    #[test]
    fn keeps_parameters_on_their_lines() {
        let (_, s) = kotlin();
        let request = SignatureRequest::of(&s);
        let list = parameter_list(ImportStyle::Kotlin, &s, &request, "\n    price: Double,\n    count: Int = 1,\n", "");
        assert_eq!(list, "\n    price: Double,\n    count: Int = 1,\n");
        // `(a,` and `b)` share their lines: they still do.
        let list = parameter_list(ImportStyle::Kotlin, &s, &request, "price: Double,\n          count: Int = 1", "    ");
        assert_eq!(list, "price: Double,\n          count: Int = 1");
        // A `// …` after the last one: `)` goes below, at the declaration.
        let mut commented = s.clone();
        commented.params[1].comments.after = vec!["// c".into()];
        let list = parameter_list(ImportStyle::Kotlin, &commented, &request, "price: Double,\n          count: Int = 1", "    ");
        assert_eq!(list, "price: Double,\n          count: Int = 1 // c\n    ");
    }
}
