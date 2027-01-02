//! IntelliJ's basic editing actions on lines, as pure edits of a text and
//! its selection (byte offsets): Duplicate Line or Selection (Ctrl+D),
//! Comment with Line Comment (Ctrl+/) and Block Comment (Ctrl+Shift+/),
//! Move Line Up / Down (Alt+Shift+↑/↓), Join Lines (Ctrl+Shift+J), Start
//! New Line (Shift+Enter), Toggle Case (Ctrl+Shift+U), Sort / Reverse
//! Lines (no default shortcut) and Transpose (⌃T on macOS).

use std::borrow::Cow;
use super::keep_comments;
use std::ops::Range;

/// The result: the whole new text and the selection in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Edited {
    pub text: String,
    pub selection: Range<usize>,
}

/// Like IntelliJ's document, format with LF. The editor keeps the actual
/// file bytes, so map the changed span back before applying the single edit.
pub struct ReformatSeparators {
    /// Offsets of CRLF breaks in the normalized text, pointing at the LF.
    crlf: Vec<usize>,
    use_crlf: bool,
}

impl ReformatSeparators {
    pub fn normalize(text: String) -> (String, Self) {
        let crlf: Vec<_> = text.match_indices("\r\n").enumerate().map(|(i, (at, _))| at - i).collect();
        // Use the first separator for new lines, as the status bar does.
        let use_crlf = crlf.first().is_some_and(|&at| text.find('\n') == Some(at + 1));
        let text = if crlf.is_empty() { text } else { text.replace("\r\n", "\n") };
        (text, Self { crlf, use_crlf })
    }

    /// Both inputs and the new caret use LF offsets. A boundary before
    /// an LF maps before the entire CRLF, never between its two bytes.
    pub fn edit(&self, old: &str, new: &str, caret: usize) -> (Range<usize>, String, usize) {
        let mut start = old.bytes().zip(new.bytes()).take_while(|(a, b)| a == b).count();
        let suffix = old.bytes().rev().zip(new.bytes().rev()).take(old.len().min(new.len()) - start).take_while(|(a, b)| a == b).count();
        while !old.is_char_boundary(start) {
            start -= 1;
        }
        let mut end = old.len() - suffix;
        while !old.is_char_boundary(end) {
            end += 1;
        }
        let new_end = new.len() - (old.len() - end);
        let extra = |offset| self.crlf.partition_point(|&at| at < offset);
        let range = start + extra(start)..end + extra(end);
        let changed = &new[start..new_end];
        if self.crlf.is_empty() {
            return (range, changed.to_owned(), caret);
        }
        // Preserve each existing separator in a mixed file. Unchanged
        // prefix and suffix stay byte-for-byte outside the edit.
        let mut breaks = old[start..end].match_indices('\n');
        let mut crlf_breaks = self.crlf[extra(start)..extra(end)].iter().copied().peekable();
        let mut replacement = String::with_capacity(changed.len());
        let mut extra_before_caret = extra(caret.min(start));
        let mut at = start;
        for part in changed.split_inclusive('\n') {
            at += part.len();
            if let Some(line) = part.strip_suffix('\n') {
                let crlf = breaks.next().map_or(self.use_crlf, |(i, _)| crlf_breaks.next_if_eq(&(start + i)).is_some());
                replacement.push_str(line);
                if crlf {
                    replacement.push('\r');
                    extra_before_caret += usize::from(at <= caret);
                }
                replacement.push('\n');
            } else {
                replacement.push_str(part);
            }
        }
        if caret > new_end {
            extra_before_caret += extra(end + (caret - new_end)) - extra(end);
        }
        (range, replacement, caret + extra_before_caret)
    }
}

/// IntelliJ's line separator for text that has none and for new files
/// (`CodeStyleSettings.getLineSeparator`): the system's.
pub const SYSTEM_CRLF: bool = cfg!(windows);

/// Whether the text's first line break is CRLF; `None` without a break.
pub fn crlf_of(text: &str) -> Option<bool> {
    text.find('\n').map(|at| text[..at].ends_with('\r'))
}

/// The text as IntelliJ's document holds it: LF only.
pub fn into_lf(text: String) -> String {
    if text.contains("\r\n") { text.replace("\r\n", "\n") } else { text }
}

/// The text as written to a file: every line break CRLF with `crlf`,
/// else as it is.
pub fn with_separators(text: &str, crlf: bool) -> Cow<'_, str> {
    if !crlf || !text.contains('\n') {
        return Cow::Borrowed(text);
    }
    Cow::Owned(text.replace("\r\n", "\n").replace('\n', "\r\n"))
}

pub fn line_start(text: &str, at: usize) -> usize {
    text[..at].rfind('\n').map_or(0, |i| i + 1)
}

pub fn line_end(text: &str, at: usize) -> usize {
    text[at..].find('\n').map_or(text.len(), |i| at + i)
}

/// Cut up to Line End (IntelliJ's `CutLineEndAction`) at every caret: from
/// the caret to its line's end, and the line break too when only blanks
/// are left before it (so at a line's end the break goes). Gives what goes
/// to the clipboard (the pieces in caret order, joined by line breaks),
/// the new text and where each caret ends up; `None` when nothing is cut.
pub fn cut_line_ends(text: &str, carets: &[usize]) -> Option<(String, String, Vec<usize>)> {
    let ranges: Vec<Range<usize>> = carets
        .iter()
        .map(|&caret| {
            let end = line_end(text, caret);
            let blank = text[caret..end].bytes().all(|b| b == b' ' || b == b'\t');
            if blank && end < text.len() { caret..end + 1 } else { caret..end }
        })
        .collect();
    if ranges.iter().all(|r| r.is_empty()) {
        return None;
    }
    let clip = ranges.iter().map(|r| &text[r.clone()]).collect::<Vec<_>>().join("\n");
    let mut sorted = ranges;
    sorted.sort_by_key(|r| r.start);
    // Carets on one line cut overlapping ranges: their union goes.
    let mut cut: Vec<Range<usize>> = Vec::new();
    for range in sorted {
        match cut.last_mut() {
            Some(last) if range.start <= last.end => last.end = last.end.max(range.end),
            _ => cut.push(range),
        }
    }
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    for range in &cut {
        out.push_str(&text[at..range.start]);
        at = range.end;
    }
    out.push_str(&text[at..]);
    let moved = |caret: usize| {
        let mut removed = 0;
        for range in &cut {
            if range.end <= caret {
                removed += range.len();
            } else if range.start < caret {
                return range.start - removed;
            } else {
                break;
            }
        }
        caret - removed
    };
    Some((clip, out, carets.iter().map(|&c| moved(c)).collect()))
}

/// What deleting a declaration at `range` removes: its whole lines, and
/// the blank line after it when the line before is blank or opens the
/// block, so no double blank line or blank line after `{` is left.
pub fn declaration_lines(text: &str, range: Range<usize>) -> Range<usize> {
    let mut start = line_start(text, range.start);
    let mut end = (line_end(text, range.end.max(range.start + 1) - 1) + 1).min(text.len());
    let before = text[..start.saturating_sub(1)].rsplit('\n').next().unwrap_or_default().trim();
    if (before.is_empty() || before.ends_with('{')) && text[end..].starts_with('\n') {
        end += 1;
    } else if before.is_empty() && start > 0 && text[end..].trim_start_matches([' ', '\t']).starts_with('}') {
        // The last member: the blank line above it goes, not one before `}`.
        start = line_start(text, start - 1);
    }
    start..end
}

/// Where the KDoc or Javadoc right above the declaration at `start` begins,
/// else `start`: it goes with the declaration.
pub fn doc_comment_start(text: &str, start: usize) -> usize {
    let line = line_start(text, start);
    let above = text[..line].trim_end();
    if !text[line..start].trim().is_empty() || !above.ends_with("*/") || text[above.len()..line].matches('\n').count() > 1 {
        return start;
    }
    match above.rfind("/*") {
        Some(open) if above[open..].starts_with("/**") && text[line_start(text, open)..open].trim().is_empty() => open,
        _ => start,
    }
}

/// Where a member ending at `end` really ends: past a comment written
/// after it on the same line, which belongs to it.
pub fn past_trailing_comment(text: &str, end: usize) -> usize {
    let rest = &text[end..line_end(text, end)];
    let comment = rest.trim_start();
    let whole = comment.starts_with("//") || (comment.starts_with("/*") && comment[2..].find("*/").is_some_and(|i| comment[2 + i + 2..].trim().is_empty()));
    if whole { end + rest.trim_end().len() } else { end }
}

/// The whole lines a selection touches (a selection ending at a line's
/// start doesn't take that line), without the last line break.
fn lines_of(text: &str, sel: &Range<usize>) -> Range<usize> {
    let end = if sel.end > sel.start && line_start(text, sel.end) == sel.end { sel.end - 1 } else { sel.end };
    line_start(text, sel.start)..line_end(text, end.max(sel.start))
}

/// An edit at every caret, as IntelliJ runs a line action once per caret:
/// from the last selection to the first, so each sees offsets that the
/// later ones didn't move. With `per_line`, a caret on lines an earlier
/// processed one already covered is dropped (Ctrl+D or Ctrl+/ act once per
/// line). The selections come back in their given order (dropped ones
/// left out); `None` when nothing changed.
pub fn each(text: &str, selections: &[Range<usize>], per_line: bool, edit: impl Fn(&str, Range<usize>) -> Option<Edited>) -> Option<(String, Vec<Range<usize>>)> {
    each_in(text, selections, false, per_line, false, edit)
}

/// Move Line / Statement Up (`up`) or Down at every caret: carets on
/// neighbouring lines move together as a block, from the edge they move
/// towards, and nothing moves when one of them can't (at the top or
/// bottom), as IntelliJ does.
pub fn each_move(text: &str, selections: &[Range<usize>], up: bool, edit: impl Fn(&str, Range<usize>) -> Option<Edited>) -> Option<(String, Vec<Range<usize>>)> {
    each_in(text, selections, up, true, true, edit)
}

/// `ascending` runs the edits from the first selection on, shifting the
/// ones still to come; otherwise from the last, shifting the ones done.
/// `strict` gives up when any edit can't be made.
fn each_in(text: &str, selections: &[Range<usize>], ascending: bool, per_line: bool, strict: bool, edit: impl Fn(&str, Range<usize>) -> Option<Edited>) -> Option<(String, Vec<Range<usize>>)> {
    let mut order: Vec<usize> = (0..selections.len()).collect();
    order.sort_by_key(|&i| selections[i].start);
    if !ascending {
        order.reverse();
    }
    let mut out = text.to_owned();
    let mut done: Vec<(usize, Range<usize>)> = Vec::new();
    let mut covered: Vec<Range<usize>> = Vec::new();
    let mut shift: isize = 0;
    let moved = |r: &Range<usize>, by: isize| (r.start as isize + by) as usize..(r.end as isize + by) as usize;
    for i in order {
        let lines = lines_of(text, &selections[i]);
        if per_line && covered.iter().any(|c| c.start <= lines.end && lines.start <= c.end) {
            continue;
        }
        covered.push(lines);
        let sel = moved(&selections[i], shift);
        match edit(&out, sel.clone()) {
            Some(edited) => {
                let delta = edited.text.len() as isize - out.len() as isize;
                if ascending {
                    shift += delta;
                } else {
                    for (_, r) in &mut done {
                        *r = moved(r, delta);
                    }
                }
                out = edited.text;
                done.push((i, edited.selection));
            }
            None if strict => return None,
            None => done.push((i, sel)),
        }
    }
    if out == text {
        return None;
    }
    done.sort_by_key(|(i, _)| *i);
    Some((out, done.into_iter().map(|(_, r)| r).collect()))
}

/// Join Lines at every caret, as IntelliJ's `JoinLinesHandler` runs once
/// per caret from the first: a caret on a line an earlier one already
/// joined joins that line again, and the other carets and selections move
/// with the text. The selections come back in their given order; `None`
/// when nothing changed.
pub fn each_join(text: &str, selections: &[Range<usize>], edit: impl Fn(&str, Range<usize>) -> Option<Edited>) -> Option<(String, Vec<Range<usize>>)> {
    let mut order: Vec<usize> = (0..selections.len()).collect();
    order.sort_by_key(|&i| selections[i].start);
    let mut out = text.to_owned();
    let mut sels = selections.to_vec();
    for i in order {
        let Some(edited) = edit(&out, sels[i].clone()) else { continue };
        let map = offset_map(&out, &edited.text);
        for (j, s) in sels.iter_mut().enumerate() {
            if j != i {
                *s = map(s.start)..map(s.end);
            }
        }
        sels[i] = edited.selection;
        out = edited.text;
    }
    (out != text).then_some((out, sels))
}

/// Where an offset of `old` lands in `new` when one stretch of it changed:
/// offsets before and after the stretch stay with their text, ones inside
/// it go to its start (as a range marker in a deleted range).
fn offset_map(old: &str, new: &str) -> impl Fn(usize) -> usize + use<> {
    let mut prefix = old.bytes().zip(new.bytes()).take_while(|(a, b)| a == b).count();
    while !(old.is_char_boundary(prefix) && new.is_char_boundary(prefix)) {
        prefix -= 1;
    }
    let most = old.len().min(new.len()) - prefix;
    let mut suffix = old.bytes().rev().zip(new.bytes().rev()).take(most).take_while(|(a, b)| a == b).count();
    while !(old.is_char_boundary(old.len() - suffix) && new.is_char_boundary(new.len() - suffix)) {
        suffix -= 1;
    }
    let old_end = old.len() - suffix;
    let new_end = new.len() - suffix;
    move |at| if at <= prefix { at } else if at >= old_end { at - old_end + new_end } else { prefix }
}

/// Ctrl+D: the caret's line copied below it (the caret goes along), or
/// the selection copied after itself and selected.
pub fn duplicate(text: &str, sel: Range<usize>) -> Edited {
    duplicate_lines(text, sel.clone(), lines_of(text, &sel))
}

/// [`duplicate`] where the caret's line is `lines` (line start to line
/// end), a visual line that a collapsed fold makes longer than one.
pub fn duplicate_lines(text: &str, sel: Range<usize>, lines: Range<usize>) -> Edited {
    if sel.is_empty() {
        let copy = format!("\n{}", &text[lines.clone()]);
        let mut out = text.to_owned();
        out.insert_str(lines.end, &copy);
        let caret = sel.start + copy.len();
        return Edited { text: out, selection: caret..caret };
    }
    let copy = text[sel.clone()].to_owned();
    let mut out = text.to_owned();
    out.insert_str(sel.end, &copy);
    Edited { text: out, selection: sel.end..sel.end + copy.len() }
}

/// The language's line comment and block comment.
pub fn comment_tokens(extension: &str) -> (Option<&'static str>, Option<(&'static str, &'static str)>) {
    match extension {
        "kt" | "kts" | "java" | "gradle" | "groovy" | "c" | "h" | "cc" | "cpp" | "hpp" | "m" | "mm" | "rs" | "go" | "js" | "ts" | "tsx" | "jsx" | "swift" | "dart" | "scala" | "cs" | "aidl" | "proto" | "json5" => {
            (Some("//"), Some(("/*", "*/")))
        }
        "py" | "sh" | "bash" | "zsh" | "yml" | "yaml" | "toml" | "properties" | "pro" | "cmake" | "rb" | "r" | "gitignore" | "dockerfile" => (Some("#"), None),
        "xml" | "html" | "htm" | "svg" => (None, Some(("<!--", "-->"))),
        "sql" | "lua" | "hs" => (Some("--"), None),
        "css" | "scss" | "less" => (None, Some(("/*", "*/"))),
        _ => (Some("//"), Some(("/*", "*/"))),
    }
}

/// Code Style › Code Generation › Comment Code: where Ctrl+/ puts `//`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct LineComments {
    /// "Line comment at first column" (else at the lines' indent).
    pub first_column: bool,
    /// "Add a space at line comment start".
    pub add_space: bool,
}

impl Default for LineComments {
    /// IntelliJ's defaults for Java and Kotlin.
    fn default() -> Self {
        Self { first_column: true, add_space: false }
    }
}

/// Ctrl+/: the selected lines (or the caret's) commented, at the first
/// column or at their indent as `style` says; uncommented when all of
/// them are. With no selection the caret moves to the next line. A
/// language without line comments (XML) wraps each line in its block
/// comment.
pub fn toggle_line_comment(text: &str, sel: Range<usize>, line: Option<&str>, block: Option<(&str, &str)>, style: LineComments) -> Edited {
    let lines = lines_of(text, &sel);
    let body = &text[lines.clone()];
    let rows: Vec<&str> = body.split('\n').collect();
    let content = |row: &str| -> bool { !row.trim().is_empty() };
    let new_rows: Vec<String> = match (line, block) {
        (Some(prefix), _) => {
            // Blank lines don't decide (IntelliJ's `CommentByLineCommentHandler`),
            // unless there is nothing else.
            let commented = rows.iter().any(|r| content(r)) && rows.iter().filter(|r| content(r)).all(|r| r.trim_start().starts_with(prefix));
            // Not at the first column: at the least indent, so the `//`s line up.
            let least = rows.iter().filter(|r| content(r)).min_by_key(|r| r.len() - r.trim_start().len()).map_or("", |r| &r[..r.len() - r.trim_start().len()]);
            let at = if style.first_column { 0 } else { least.len() };
            let space = if style.add_space { " " } else { "" };
            rows.iter()
                .map(|r| {
                    if !content(r) && commented {
                        r.to_string()
                    } else if !content(r) {
                        // A blank line gets the `//` too, at the code's indent
                        // and without the space.
                        format!("{}{prefix}", if style.first_column { "" } else { least })
                    } else if commented {
                        let i = r.find(prefix).unwrap_or(0);
                        let rest = &r[i + prefix.len()..];
                        // The space the setting adds goes with the `//`.
                        let rest = if style.add_space { rest.strip_prefix(' ').unwrap_or(rest) } else { rest };
                        // Nothing but spaces left: an empty line.
                        if r[..i].trim().is_empty() && rest.trim().is_empty() {
                            return String::new();
                        }
                        format!("{}{rest}", &r[..i])
                    } else {
                        let at = at.min(r.len());
                        format!("{}{prefix}{space}{}", &r[..at], &r[at..])
                    }
                })
                .collect()
        }
        (None, Some((open, close))) => {
            let commented = rows.iter().filter(|r| content(r)).all(|r| r.trim().starts_with(open) && r.trim().ends_with(close));
            rows.iter()
                .map(|r| {
                    if !content(r) {
                        r.to_string()
                    } else if commented {
                        let indent = &r[..r.len() - r.trim_start().len()];
                        let inner = r.trim().strip_prefix(open).and_then(|s| s.strip_suffix(close)).unwrap_or(r.trim());
                        format!("{indent}{}", inner.trim())
                    } else {
                        let indent = &r[..r.len() - r.trim_start().len()];
                        format!("{indent}{open} {} {close}", r.trim())
                    }
                })
                .collect()
        }
        (None, None) => return Edited { text: text.to_owned(), selection: sel },
    };
    let replaced = new_rows.join("\n");
    let mut out = text.to_owned();
    out.replace_range(lines.clone(), &replaced);
    let delta = replaced.len() as isize - body.len() as isize;
    if sel.is_empty() {
        // The caret to the same column of the next line.
        let new_end = (lines.end as isize + delta) as usize;
        let col = sel.start - lines.start;
        let next = (new_end + 1).min(out.len());
        let caret = if new_end < out.len() { (next + col).min(line_end(&out, next)) } else { (sel.start as isize + delta.max(0)) as usize };
        return Edited { text: out, selection: caret..caret };
    }
    // The whole commented lines selected.
    Edited { selection: lines.start..(lines.end as isize + delta) as usize, text: out }
}

/// Ctrl+Shift+/, after IntelliJ's `CommentByBlockCommentHandler`: the
/// selection wrapped in the block comment, the comments already in it
/// left alone (`/*a*//*b*/` rather than nested); whole selected lines get
/// `/*` and `*/` on lines of their own at the code's indent. A selection
/// that is only block comments, or the caret inside one, is uncommented,
/// a marker alone on its line going with its line. With no selection
/// elsewhere, an empty comment at the caret.
pub fn toggle_block_comment(text: &str, sel: Range<usize>, block: (&str, &str)) -> Edited {
    let (open, close) = block;
    if let Some(done) = uncomment_blocks(text, sel.clone(), open, close) {
        return done;
    }
    let mut out = text.to_owned();
    if sel.is_empty() {
        out.insert_str(sel.start, &format!("{open}{close}"));
        let caret = sel.start + open.len();
        return Edited { text: out, selection: caret..caret };
    }
    let comments = block_comments_in(text, sel.clone(), open, close);
    let whole_lines = sel.start == line_start(text, sel.start) && text[..sel.end].ends_with('\n');
    if whole_lines && comments.is_empty() {
        let indent = text[sel.clone()]
            .lines()
            .filter(|l| !l.trim().is_empty())
            .map(|l| &l[..l.len() - l.trim_start().len()])
            .min_by_key(|i| i.len())
            .unwrap_or("");
        let wrapped = format!("{indent}{open}\n{}{indent}{close}\n", &text[sel.clone()]);
        out.replace_range(sel.clone(), &wrapped);
        return Edited { text: out, selection: sel.start..sel.start + wrapped.len() };
    }
    // Each stretch between the comments already there gets its own.
    let mut wrapped = String::new();
    let mut at = sel.start;
    for c in comments.iter().cloned().chain(std::iter::once(sel.end..sel.end)) {
        let part = &text[at..c.start];
        if part.trim().is_empty() {
            wrapped.push_str(part);
        } else {
            wrapped.push_str(&format!("{open}{part}{close}"));
        }
        wrapped.push_str(&text[c.clone()]);
        at = c.end;
    }
    out.replace_range(sel.clone(), &wrapped);
    Edited { text: out, selection: sel.start..sel.start + wrapped.len() }
}

/// The block comments wholly inside `range`, in order.
fn block_comments_in(text: &str, range: Range<usize>, open: &str, close: &str) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    let mut at = range.start;
    while let Some(i) = text[at..range.end].find(open) {
        let start = at + i;
        let Some(j) = text[start + open.len()..range.end].find(close) else { break };
        let end = start + open.len() + j + close.len();
        found.push(start..end);
        at = end;
    }
    found
}

/// The comments to take out: those the selection is made of (blank text
/// between them aside), or with no selection the one around the caret.
fn uncomment_blocks(text: &str, sel: Range<usize>, open: &str, close: &str) -> Option<Edited> {
    let comments = if sel.is_empty() {
        let start = text[..sel.start].rfind(open)?;
        let end = start + open.len() + text[start + open.len()..].find(close)? + close.len();
        if sel.start > end {
            return None;
        }
        vec![start..end]
    } else {
        let comments = block_comments_in(text, sel.clone(), open, close);
        let mut at = sel.start;
        for c in &comments {
            if !text[at..c.start].trim().is_empty() {
                return None;
            }
            at = c.end;
        }
        if comments.is_empty() || !text[at..sel.end].trim().is_empty() {
            return None;
        }
        comments
    };
    // Each marker goes; one alone on its line takes the line with it.
    let mut cuts: Vec<Range<usize>> = Vec::new();
    for c in &comments {
        for marker in [c.start..c.start + open.len(), c.end - close.len()..c.end] {
            let (from, to) = (line_start(text, marker.start), line_end(text, marker.end));
            let alone = text[from..marker.start].trim().is_empty() && text[marker.end..to].trim().is_empty();
            cuts.push(if alone && to < text.len() { from..to + 1 } else { marker });
        }
    }
    let mut out = text.to_owned();
    let (mut start, mut end) = (sel.start.min(comments[0].start), sel.end.max(comments[comments.len() - 1].end));
    for cut in cuts.iter().rev() {
        out.replace_range(cut.clone(), "");
        let removed = cut.len();
        if cut.start < start {
            start -= removed.min(start - cut.start);
        }
        end -= removed;
    }
    let selection = if sel.is_empty() { let c = sel.start.saturating_sub(cuts.iter().filter(|c| c.end <= sel.start).map(|c| c.len()).sum()); c..c } else { start..end.max(start) };
    Some(Edited { text: out, selection })
}

/// Alt+Shift+↑/↓: the selected lines (or the caret's) swapped with the
/// line above or below, the selection moving with them.
pub fn move_lines(text: &str, sel: Range<usize>, up: bool) -> Option<Edited> {
    let lines = lines_of(text, &sel);
    let block = &text[lines.clone()];
    if up {
        if lines.start == 0 {
            return None;
        }
        let above = line_start(text, lines.start - 1)..lines.start - 1;
        let mut out = text.to_owned();
        out.replace_range(above.start..lines.end, &format!("{block}\n{}", &text[above.clone()]));
        let shift = lines.start - above.start;
        return Some(Edited { text: out, selection: sel.start - shift..sel.end - shift });
    }
    if lines.end >= text.len() {
        return None;
    }
    let below = lines.end + 1..line_end(text, lines.end + 1);
    let mut out = text.to_owned();
    out.replace_range(lines.start..below.end, &format!("{}\n{block}", &text[below.clone()]));
    let shift = below.len() + 1;
    Some(Edited { text: out, selection: sel.start + shift..sel.end + shift })
}

/// What Join Lines knows of the file's language, for IntelliJ's
/// `CommentJoinLinesHandler` and Java's `DeclarationJoinLinesHandler`.
#[derive(Clone, Copy, Default)]
pub struct JoinSyntax<'a> {
    /// The line comment prefix (`//`, `#`).
    pub line_comment: Option<&'a str>,
    /// Block comments end with `*/`, their lines starting with `*`.
    pub stars: bool,
    /// Java: `int x;` + `x = 1;` join into `int x = 1;`, `"a" +` + `"b"`
    /// into `"ab"`, and a block of one statement loses its braces.
    pub java: bool,
    /// Java's Force braces › 'if', 'for', 'while' set to Always: those
    /// blocks keep their braces.
    pub forced_braces: [bool; 3],
    /// Kotlin: `val x: Int` + `x = 1` join into `val x: Int = 1`, strings
    /// and one-statement blocks as in Java, and two statements get a `;`.
    pub kotlin: bool,
}

/// The language-aware joins of the break between `left` (the end of the
/// line starting at `from`) and the line `next_start..next_end`: what to
/// replace, with what, and where the caret goes after.
fn smart_join(text: &str, from: usize, left: usize, next_start: usize, next_end: usize, syntax: JoinSyntax) -> Option<(Range<usize>, String, usize)> {
    let left_line = &text[from..left];
    let next_line = &text[next_start..next_end];
    let lead = left_line.len() - left_line.trim_start().len();
    if syntax.kotlin {
        if let Some(joined) = join_kotlin_property(left_line, next_line) {
            return Some((from + lead..next_end, joined, from + lead));
        }
        if let Some(done) = kotlin_elvis(text, from, left, next_start) {
            return Some(done);
        }
        if let Some(done) = when_entries(text, from, left, next_start) {
            return Some(done);
        }
        if let Some(comma) = redundant_trailing_comma(left_line, next_line) {
            let indent = next_line.len() - next_line.trim_start().len();
            return Some((from + comma..next_start + indent, String::new(), from + comma));
        }
    }
    if let Some((quote, next_quote)) = join_literals(left_line, next_line) {
        return Some((from + quote..next_start + next_quote + 1, String::new(), from + quote));
    }
    if let Some(done) = nested_if(text, from, left, next_start, syntax.kotlin) {
        return Some(done);
    }
    if let Some(done) = expression_body(text, from, left, next_start, syntax) {
        return Some(done);
    }
    if let Some((statement, close_end)) = unwrap_block(text, from, left, next_start, syntax) {
        return Some((left - 1..close_end, statement, left - 1));
    }
    if syntax.java {
        if let Some((joined, caret)) = merge_declarations(left_line, next_line).or_else(|| merge_case_labels(left_line, next_line)) {
            return Some((from + lead..next_end, joined, from + lead + caret));
        }
        let joined = join_declaration(left_line, next_line)?;
        let caret = from + lead + joined.len();
        return Some((from + lead..next_end, joined, caret));
    }
    let indent = next_line.len() - next_line.trim_start().len();
    // The `;` goes before the comments that end the line.
    let code = before_comments(left_line);
    let (code_end, comments) = (from + code.len(), left_line[code.len()..].trim_start());
    kotlin_statements(text, from, code, next_line.trim_start()).then(|| {
        if comments.is_empty() {
            (left..next_start + indent, "; ".to_owned(), left + 1)
        } else {
            (code_end..next_start + indent, format!("; {comments} "), code_end + 2 + comments.len())
        }
    })
}

/// `line` up to the `/* … */` comments that end it.
fn before_comments(line: &str) -> &str {
    let mut code = line.trim_end();
    while let Some((before, _)) = code.strip_suffix("*/").and_then(|c| c.rsplit_once("/*")) {
        code = before.trim_end();
    }
    code
}

/// Kotlin's `JoinInitializerAndIfToElvisHandler`: a local `val x = foo()`
/// whose next statement is `if (x == null) return` (or `null == x`,
/// `x !is T`, the jump alone in braces, no `else`) as
/// `val x = foo() ?: return` (`foo() as? T ?: return`); an explicit
/// nullable type of a `val` loses its `?`. The caret goes to the
/// initializer, where IntelliJ puts it.
fn kotlin_elvis(text: &str, from: usize, left: usize, next_start: usize) -> Option<(Range<usize>, String, usize)> {
    let left_line = &text[from..left];
    let lead = &left_line[..left_line.len() - left_line.trim_start().len()];
    let code = left_line.trim();
    let is_val = code.starts_with("val ");
    if !is_val && !code.starts_with("var ") || code.contains("//") {
        return None;
    }
    let after_keyword = code[4..].trim_start();
    let name_len = after_keyword.find(|c: char| !(c.is_alphanumeric() || c == '_')).unwrap_or(after_keyword.len());
    let name = &after_keyword[..name_len];
    let bytes = code.as_bytes();
    let eq = (0..bytes.len()).find(|&i| {
        bytes[i] == b'=' && bytes.get(i + 1) != Some(&b'=') && (i == 0 || !b"=!<>".contains(&bytes[i - 1]))
    })?;
    let ty = code[code.len() - after_keyword.len() + name_len..eq].trim();
    let ty = match ty.strip_prefix(':') {
        Some(ty) => Some(ty.trim()),
        None if ty.is_empty() => None,
        None => return None,
    };
    // IntelliJ gives a `var` without a type the initializer's type; that
    // takes type inference, so such a `var` joins plainly.
    if name.is_empty() || !is_val && ty.is_none() {
        return None;
    }
    let init = code[eq + 1..].trim();
    if init.is_empty() || !balanced(init) || init.ends_with(['+', '-', '*', '/', '%', '.', ',', '(', '=', '&', '|', ':', '?']) {
        return None;
    }
    // The `if` right below, at the declaration's indent.
    let next_end = line_end(text, next_start);
    let next_line = &text[next_start..next_end];
    let next_code = next_line.strip_prefix(lead)?;
    if next_code.starts_with(char::is_whitespace) {
        return None;
    }
    let (cond, rest) = if_header(next_code)?;
    let typed = match cond.split_once(" !is ") {
        Some((var, checked)) if var.trim() == name && !checked.trim().ends_with('?') => Some(checked.trim()),
        Some(_) => return None,
        None => {
            let (a, b) = cond.split_once("==")?;
            let (a, b) = (a.trim(), b.trim());
            if !(a == name && b == "null" || a == "null" && b == name) {
                return None;
            }
            None
        }
    };
    let rest = rest.trim();
    let (jump, end) = match rest {
        "{" => {
            let body_start = next_end + 1;
            let body_end = line_end(text, body_start.min(text.len()));
            let close_start = body_end + 1;
            if body_start > text.len() || close_start > text.len() {
                return None;
            }
            let close_end = line_end(text, close_start);
            if text[close_start..close_end] != format!("{lead}}}") {
                return None;
            }
            (text[body_start..body_end].trim(), close_end)
        }
        _ => match rest.strip_prefix('{').and_then(|r| r.strip_suffix('}')) {
            Some(inner) => (inner.trim(), next_end),
            None => (rest, next_end),
        },
    };
    let is_jump = ["return", "throw", "break", "continue"]
        .iter()
        .any(|k| jump.strip_prefix(k).is_some_and(|r| r.is_empty() || r.starts_with([' ', '@', '('])));
    let mentions = jump.split(|c: char| !(c.is_alphanumeric() || c == '_')).any(|w| w == name);
    if !is_jump || mentions || jump.contains("//") || jump.contains(['{', '}']) {
        return None;
    }
    if text[end..].split('\n').skip(1).find(|l| !l.trim().is_empty()).is_some_and(|l| l.trim_start().starts_with("else")) {
        return None;
    }
    let init = init.strip_suffix(jump).and_then(|i| i.trim_end().strip_suffix("?:")).map_or(init, str::trim_end);
    let left_operand = match typed {
        Some(checked) if init.contains(' ') => format!("({init}) as? {checked}"),
        Some(checked) => format!("{init} as? {checked}"),
        None => init.to_owned(),
    };
    let head = match ty {
        Some(ty) if is_val => format!("{}: {}", &code[..code.len() - after_keyword.len() + name_len], ty.strip_suffix('?').unwrap_or(ty)),
        _ => code[..eq].trim_end().to_owned(),
    };
    let joined = format!("{lead}{head} = {left_operand} ?: {jump}");
    let caret = from + lead.len() + head.len() + " = ".len();
    Some((from..end, joined, caret))
}

/// Kotlin's `JoinWhenEntryHandler`: two `when` branches, each on its
/// line, as one branch when they lead to the same expression
/// (`1 -> foo()` + `2 -> foo()` → `1, 2 -> foo()`; ` || ` with no
/// subject), else joined by `; `, as for an `else` branch.
fn when_entries(text: &str, from: usize, left: usize, next_start: usize) -> Option<(Range<usize>, String, usize)> {
    let left_line = &text[from..left];
    let lead = &left_line[..left_line.len() - left_line.trim_start().len()];
    let code = left_line.trim();
    let next_line = &text[next_start..line_end(text, next_start)];
    let next_code = next_line.strip_prefix(lead)?.trim_end();
    if next_code.starts_with(char::is_whitespace) || [code, next_code].iter().any(|c| c.contains("//") || c.contains("/*") || !balanced(c)) {
        return None;
    }
    let subject = when_subject(&text[..from])?;
    let (arrow, next_arrow) = (arrow_at(code)?, arrow_at(next_code)?);
    let expression = code[arrow + 2..].trim();
    if expression.is_empty() {
        return None;
    }
    let condition = code[..arrow].trim_end();
    if next_code[..next_arrow].trim() == "else" || next_code[next_arrow + 2..].trim() != expression {
        let end = from + lead.len() + code.len();
        return Some((end..next_start + lead.len(), "; ".to_owned(), end + 1));
    }
    let separator = if subject { ", " } else { " || " };
    Some((from + lead.len() + condition.len()..next_start + lead.len(), separator.to_owned(), from + lead.len()))
}

/// Inside a `when` block (the innermost `{` still open before a line
/// start): whether it has a subject, `when (x) {`.
fn when_subject(before: &str) -> Option<bool> {
    let mut depth = 0i32;
    for line in before.lines().rev() {
        let code = line.trim();
        if code.starts_with("//") || code.starts_with('*') {
            continue;
        }
        for c in code.chars().rev() {
            match c {
                '}' => depth += 1,
                '{' if depth == 0 => {
                    let at = code.split(|c: char| !(c.is_alphanumeric() || c == '_')).position(|w| w == "when")?;
                    let word_start: usize = code.split(|c: char| !(c.is_alphanumeric() || c == '_')).take(at).map(|w| w.len() + 1).sum();
                    return Some(code[word_start + "when".len()..].trim_start().starts_with('('));
                }
                '{' => depth -= 1,
                _ => {}
            }
        }
    }
    None
}

/// A branch's `->`, outside strings and brackets.
fn arrow_at(code: &str) -> Option<usize> {
    let bytes = code.as_bytes();
    let mut depth = 0i32;
    let mut quote = None;
    let mut i = 0;
    while i < bytes.len() {
        let c = bytes[i];
        match (quote, c) {
            (Some(_), b'\\') => i += 1,
            (Some(q), c) if c == q => quote = None,
            (Some(_), _) => {}
            (None, b'"' | b'\'') => quote = Some(c),
            (None, b'(' | b'[' | b'{') => depth += 1,
            (None, b')' | b']' | b'}') => depth -= 1,
            (None, b'-') if depth == 0 && bytes.get(i + 1) == Some(&b'>') => return Some(i),
            _ => {}
        }
        i += 1;
    }
    None
}

/// Kotlin's `JoinWithTrailingCommaHandler`: a trailing `,` before a closing
/// bracket that the join brings onto its opener's line (`foo(a, b,` +
/// `)`), now redundant; its offset in `left`.
fn redundant_trailing_comma(left: &str, next: &str) -> Option<usize> {
    let code = left.trim_end();
    let close = next.trim_start().chars().next()?;
    if !code.ends_with(',') || !matches!(close, ')' | ']') || code.contains("//") {
        return None;
    }
    let (open, shut) = if close == ')' { ('(', ')') } else { ('[', ']') };
    let mut depth = 0i32;
    let mut quote = None;
    let mut chars = code.chars();
    while let Some(c) = chars.next() {
        match (quote, c) {
            (Some(_), '\\') => {
                chars.next();
            }
            (Some(q), c) if c == q => quote = None,
            (Some(_), _) => {}
            (None, '"' | '\'') => quote = Some(c),
            (None, c) if c == open => depth += 1,
            (None, c) if c == shut => depth -= 1,
            _ => {}
        }
    }
    (depth > 0).then_some(code.len() - 1)
}

/// Whether the brackets of `code` (outside strings) all close.
fn balanced(code: &str) -> bool {
    let mut depth = 0i32;
    let mut quote = None;
    let mut chars = code.chars();
    while let Some(c) = chars.next() {
        match (quote, c) {
            (Some(_), '\\') => {
                chars.next();
            }
            (Some(q), c) if c == q => quote = None,
            (Some(_), _) => {}
            (None, '"' | '\'') => quote = Some(c),
            (None, '(' | '[' | '{') => depth += 1,
            (None, ')' | ']' | '}') => {
                depth -= 1;
                if depth < 0 {
                    return false;
                }
            }
            _ => {}
        }
    }
    depth == 0 && quote.is_none()
}

/// Kotlin's `JoinDeclarationAndAssignmentHandler`: a property without an
/// initializer (`val x: Int`) and the assignment to it on the next line
/// (`x = 1`) as `val x: Int = 1`.
fn join_kotlin_property(left: &str, next: &str) -> Option<String> {
    // Empty statements after it (`val x: Int; ;`) go.
    let head = left.trim().trim_end_matches([';', ' ', '\t']);
    let words: Vec<&str> = head.split_whitespace().collect();
    let at = words.iter().position(|w| *w == "val" || *w == "var")?;
    let modifiers = ["private", "internal", "protected", "public", "override", "final", "open"];
    if !words[..at].iter().all(|w| modifiers.contains(w) || w.starts_with('@')) || head.contains(['=', '{', '}', ';']) || head.contains("//") || words.contains(&"by") {
        return None;
    }
    let name = words.get(at + 1)?.split(':').next()?;
    let name = name.strip_prefix('`').and_then(|n| n.strip_suffix('`')).unwrap_or(name);
    if name.is_empty() || !name.chars().all(|c| c.is_alphanumeric() || c == '_') {
        return None;
    }
    // `x = 1` or `` `x` = 1 ``.
    let next = next.trim();
    let quoted = format!("`{name}`");
    let rest = next.strip_prefix(quoted.as_str()).or_else(|| next.strip_prefix(name).filter(|r| !r.starts_with(|c: char| c.is_alphanumeric() || c == '_')))?;
    let value = rest.trim_start().strip_prefix('=')?;
    if value.starts_with('=') || value.trim().is_empty() {
        return None;
    }
    Some(format!("{head} = {}", value.trim()))
}

/// Kotlin's `JoinStatementsAddSemicolonHandler`: whether two statements
/// meet at this break, so that joining them needs a `;` between: the
/// first (`left_line`) ends complete, the second (`next`) starts a new
/// statement, and they sit in a function body or lambda (a property
/// declaration anywhere).
fn kotlin_statements(text: &str, from: usize, left_line: &str, next: &str) -> bool {
    let mut code = left_line.trim();
    while let Some((_, after)) = code.strip_prefix("/*").and_then(|c| c.split_once("*/")) {
        code = after.trim_start();
    }
    if code.is_empty() || next.is_empty() || has_line_comment(code, "//") || code.starts_with("/*") || code.starts_with('*') || code.starts_with('@') && !code.contains(' ') {
        return false;
    }
    let open = code.ends_with(['{', '(', '[', ',', '=', '+', '-', '*', '/', '%', '&', '|', '.', '?', ':', '<', '>', '!', ';']) || code.ends_with("->");
    let mut balance = 0i32;
    let mut quote = None;
    let mut chars = code.chars();
    while let Some(c) = chars.next() {
        match (quote, c) {
            (Some(_), '\\') => {
                chars.next();
            }
            (Some(q), c) if c == q => quote = None,
            (Some(_), _) => {}
            (None, '"' | '\'') => quote = Some(c),
            (None, '(' | '[') => balance += 1,
            (None, ')' | ']') => balance -= 1,
            _ => {}
        }
    }
    if open || balance > 0 || quote.is_some() {
        return false;
    }
    let first = next.chars().next().unwrap_or(' ');
    let word = next.split(|c: char| !(c.is_alphanumeric() || c == '_')).next().unwrap_or("");
    let property = code.split_whitespace().take_while(|w| *w != "=").any(|w| w == "val" || w == "var");
    // A property's accessors: `var x = 1` / `get() = 42`, `get() = 0` /
    // `set(v) {}`, and the last accessor before the next declaration.
    if accessor(next) {
        return property && code.contains('=') || accessor(code);
    }
    if !(first.is_alphanumeric() || matches!(first, '_' | '"' | '\'' | '(' | '!' | '@' | '`')) || ["else", "catch", "finally", "get", "set", "by", "where", "as", "is", "in"].contains(&word) || next.starts_with("//") {
        return false;
    }
    if accessor(code) {
        return true;
    }
    // A block ending the line: where its statement sits decides.
    if code.ends_with('}') {
        let close = from + left_line.trim_end().len() - 1;
        let mut depth = 0i32;
        for (i, c) in text[..=close].char_indices().rev() {
            match c {
                '}' => depth += 1,
                '{' => {
                    depth -= 1;
                    if depth == 0 {
                        return in_function_body(&text[..line_start(text, i)]);
                    }
                }
                _ => {}
            }
        }
        return false;
    }
    property || in_function_body(&text[..from])
}

/// A property accessor's line: `get() = …`, `private set(value) {…}`.
fn accessor(line: &str) -> bool {
    let mut l = line.trim_start();
    for modifier in ["private ", "internal ", "protected ", "public ", "override "] {
        l = l.strip_prefix(modifier).unwrap_or(l).trim_start();
    }
    ["get(", "set(", "get (", "set ("].iter().any(|p| l.starts_with(p))
}

/// Whether the text ending at a line start is inside a function body or
/// lambda: the innermost `{` still open is not a class body, a `when`
/// or the top level.
fn in_function_body(before: &str) -> bool {
    let mut depth = 0i32;
    for line in before.lines().rev() {
        let code = line.trim();
        if code.starts_with("//") || code.starts_with('*') {
            continue;
        }
        for c in code.chars().rev() {
            match c {
                '}' => depth += 1,
                '{' if depth == 0 => {
                    let words: Vec<&str> = code.split(|c: char| !(c.is_alphanumeric() || c == '_')).collect();
                    return !["class", "object", "interface", "when"].iter().any(|w| words.contains(w)) || words.contains(&"fun");
                }
                '{' => depth -= 1,
                _ => {}
            }
        }
    }
    false
}

/// Ctrl+Shift+J: the next line (or the selected lines) joined to the
/// caret's with a single space, its indent removed; the caret at the join,
/// or a selection kept with the caret at its end. A selection within one
/// line joins nothing (IntelliJ's `JoinLinesHandler` joins the lines from
/// the selection's first to its last).
#[cfg(test)]
pub fn join_lines(text: &str, sel: Range<usize>) -> Option<Edited> {
    join_lines_in(text, sel, JoinSyntax::default())
}

/// `join_lines`, where two line comments become one (the second's prefix
/// dropped), a block comment's next line loses its leading `*`, and in
/// Java a declaration takes the assignment below it as its initializer.
pub fn join_lines_in(text: &str, sel: Range<usize>, syntax: JoinSyntax) -> Option<Edited> {
    let lines = lines_of(text, &sel);
    if !sel.is_empty() && !text[lines.clone()].contains('\n') {
        return None;
    }
    let mut out = text.to_owned();
    let mut end = if sel.is_empty() { lines.end } else { line_start(text, lines.end).saturating_sub(1) };
    if end >= out.len() {
        return None;
    }
    let mut caret = end;
    // Whether the line's `// …` was just made a block comment.
    let mut converted = false;
    // Join each break from the first through `end`.
    let mut at = lines.start;
    loop {
        let Some(nl) = out[at..].find('\n').map(|i| at + i) else { break };
        if nl > end {
            break;
        }
        let next_start = nl + 1;
        let mut indent = out[next_start..].len() - out[next_start..].trim_start_matches([' ', '\t']).len();
        let left = out[..nl].trim_end_matches([' ', '\t']).len();
        let left_line = &out[line_start(&out, nl)..left];
        if sel.is_empty() && left_line.trim().is_empty() {
            // A blank line goes, the next one keeping its indent; the caret
            // before its code (IntelliJ joins into the whitespace).
            let from = line_start(&out, nl);
            let removed = next_start - from;
            out.replace_range(from..next_start, "");
            caret = from + indent;
            end = end.saturating_sub(removed);
            at = caret;
            if sel.is_empty() {
                break;
            }
            continue;
        }
        let next_end = line_end(&out, next_start);
        // Code joined after a `// …` would be part of it.
        let code = out[next_start..next_end].trim_start();
        if syntax.stars
            && syntax.line_comment == Some("//")
            && !code.is_empty()
            && !code.starts_with("//")
            && let Some(comment) = keep_comments::line_comment_at_end(&out[..left])
        {
            let block = keep_comments::as_block(&out[comment..left]);
            end = end + block.len() - (left - comment);
            out.replace_range(comment..left, &block);
            converted = true;
            continue;
        }
        // Java puts no space after such a comment.
        let tight = std::mem::take(&mut converted) && syntax.java;
        if syntax.java || syntax.kotlin {
            if let Some((range, with, new_caret)) = smart_join(&out, line_start(&out, nl), left, next_start, next_end, syntax) {
                end = (end + with.len()).saturating_sub(range.len());
                out.replace_range(range, &with);
                caret = new_caret;
                at = caret;
                if sel.is_empty() {
                    break;
                }
                continue;
            }
        }
        let mut comment = false;
        let next = &out[next_start + indent..next_end];
        let left_code = left_line.trim_start();
        if syntax.stars && next.starts_with('*') && !next.starts_with("*/") && (left_code.starts_with("/*") || left_code.starts_with('*')) && !left_code.ends_with("*/") {
            // ` * like this` inside a block comment.
            indent += 1 + next[1..].len() - next[1..].trim_start_matches([' ', '\t']).len();
            comment = true;
        } else if let Some(prefix) = syntax.line_comment.filter(|p| next.starts_with(p) && has_line_comment(left_line, p) && !left_code.ends_with("*/")) {
            indent += prefix.len() + next[prefix.len()..].len() - next[prefix.len()..].trim_start_matches([' ', '\t']).len();
            comment = true;
        }
        let next_is_empty = out[next_start + indent..].starts_with('\n') || next_start + indent == out.len();
        let joiner = if next_is_empty || tight || !comment && (out[..left].ends_with(['(', '[']) || out[next_start + indent..].starts_with([')', ']', '.', ','])) { "" } else { " " };
        out.replace_range(left..next_start + indent, joiner);
        caret = left;
        let mut removed = next_start + indent - left - joiner.len();
        // Kotlin's `JoinWithTrailingCommaHandler`: a list now on one line
        // loses its trailing comma.
        if syntax.kotlin {
            if let Some(comma) = joined_trailing_comma(&out, left) {
                caret = comma.start;
                removed += comma.len();
                out.replace_range(comma, "");
            }
        }
        end = end.saturating_sub(removed);
        at = left + joiner.len();
        if sel.is_empty() {
            break;
        }
    }
    if !sel.is_empty() {
        let map = offset_map(text, &out);
        return Some(Edited { selection: map(sel.start)..map(sel.end), text: out });
    }
    Some(Edited { text: out, selection: caret..caret })
}

/// The trailing comma (with the spaces before a bracket) of a list that
/// the join at `join` in `text` put on one line: its opening bracket
/// before the join, the comma and the closing bracket (or a lambda's or
/// `when` branch's `->`) after it.
fn joined_trailing_comma(text: &str, join: usize) -> Option<Range<usize>> {
    let line_at = line_start(text, join);
    let line = &text[line_at..line_end(text, join)];
    let mut at = join - line_at;
    // A comma just before the join (`3,/**/` + `]`) counts too.
    let mut before = line[..at].trim_end();
    while let Some(open) = before.strip_suffix("*/").and_then(|b| b.rfind("/*")) {
        before = before[..open].trim_end();
    }
    if before.ends_with(',') {
        at = before.len() - 1;
    }
    let join = line_at + at;
    let mut depth = 0i32;
    let mut quote = None;
    let mut chars = line[at..].char_indices();
    while let Some((i, c)) = chars.next() {
        match (quote, c) {
            (Some(_), '\\') => {
                chars.next();
            }
            (Some(q), c) if c == q => quote = None,
            (Some(_), _) => {}
            (None, '"' | '\'') => quote = Some(c),
            (None, '(' | '[' | '{') => depth += 1,
            (None, ')' | ']' | '}') => {
                depth -= 1;
                if depth < 0 {
                    return None;
                }
            }
            (None, ',') if depth == 0 => {
                // What follows, past spaces and block comments.
                let mut rest = &line[at + i + 1..];
                loop {
                    let trimmed = rest.trim_start();
                    match trimmed.strip_prefix("/*").and_then(|r| r.find("*/").map(|e| &r[e + 2..])) {
                        Some(after) => rest = after,
                        None => {
                            rest = trimmed;
                            break;
                        }
                    }
                }
                let comma = join + i;
                if rest.starts_with("->") {
                    // Unless the conditions or parameters go on above.
                    let above = text[..line_at].trim_end();
                    return (!above.ends_with(',')).then_some(comma..comma + 1);
                }
                let close = rest.chars().next()?;
                let open = match close {
                    ')' => '(',
                    ']' => '[',
                    '>' => '<',
                    _ => continue,
                };
                // The list's opening bracket is on this line, before the join.
                let mut balance = 0i32;
                for c in line[..at].chars() {
                    if c == open {
                        balance += 1;
                    } else if c == close && balance > 0 {
                        balance -= 1;
                    }
                }
                if balance == 0 {
                    return None;
                }
                let spaces = &line[at + i + 1..];
                let end = if spaces.trim_start().starts_with(close) { comma + 1 + spaces.len() - spaces.trim_start().len() } else { comma + 1 };
                return Some(comma..end);
            }
            _ => {}
        }
    }
    None
}

/// Whether `line` holds a line comment starting with `prefix`, outside
/// string and character literals.
fn has_line_comment(line: &str, prefix: &str) -> bool {
    line_comment_at(line, prefix).is_some()
}

/// Where the line comment starting with `prefix` begins in `line`,
/// outside string and character literals.
fn line_comment_at(line: &str, prefix: &str) -> Option<usize> {
    let mut quote = None;
    let mut chars = line.char_indices();
    while let Some((i, c)) = chars.next() {
        match (quote, c) {
            (Some(_), '\\') => {
                chars.next();
            }
            (Some(q), c) if c == q => quote = None,
            (Some(_), _) => {}
            (None, '"' | '\'') => quote = Some(c),
            (None, _) if line[i..].starts_with(prefix) => return Some(i),
            _ => {}
        }
    }
    None
}

/// Java's `LiteralJoinLinesHandler`: `"a" +` (or `"a"`) ending `left`
/// and `"b"` (or `+ "b"`) starting `next`, as the offsets of the quotes
/// that go (the first in `left`, the second in `next`).
fn join_literals(left: &str, next: &str) -> Option<(usize, usize)> {
    let code = left.trim_end();
    let before_plus = code.strip_suffix('+').map(str::trim_end);
    let plus = before_plus.is_some();
    let code = before_plus.unwrap_or(code);
    if !code.ends_with('"') || code.ends_with("\"\"\"") {
        return None;
    }
    // The quote closes a string: the line's quotes outside character
    // literals and escapes pair up.
    let mut quotes = 0;
    let mut chars = code.chars();
    let mut in_char = false;
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                chars.next();
            }
            '\'' if quotes % 2 == 0 => in_char = !in_char,
            '"' if !in_char => quotes += 1,
            _ => {}
        }
    }
    if quotes % 2 != 0 {
        return None;
    }
    let indent = next.len() - next.trim_start().len();
    let rest = &next[indent..];
    let rest_at = match rest.strip_prefix('+') {
        Some(after) if !plus => indent + 1 + after.len() - after.trim_start().len(),
        None if plus => indent,
        _ => return None,
    };
    let opening = &next[rest_at..];
    if !opening.starts_with('"') || opening.starts_with("\"\"\"") {
        return None;
    }
    Some((code.len() - 1, rest_at))
}

/// `if (cond)` at the start of `code`: the condition and what follows its
/// `)`.
fn if_header(code: &str) -> Option<(&str, &str)> {
    let open = code.strip_prefix("if")?.trim_start();
    let inner = open.strip_prefix('(')?;
    let start = code.len() - inner.len();
    let mut depth = 1;
    let mut quote = None;
    let mut chars = inner.char_indices();
    while let Some((i, c)) = chars.next() {
        match (quote, c) {
            (Some(_), '\\') => {
                chars.next();
            }
            (Some(q), c) if c == q => quote = None,
            (Some(_), _) => {}
            (None, '"' | '\'') => quote = Some(c),
            (None, '(') => depth += 1,
            (None, ')') => {
                depth -= 1;
                if depth == 0 {
                    return Some((inner[..i].trim(), &code[start + i + 1..]));
                }
            }
            _ => {}
        }
    }
    None
}

/// A condition as an operand of `&&`: in parentheses when it holds an
/// operator binding looser (`||`; Java's `?:` and assignments).
fn and_operand(cond: &str, kotlin: bool) -> String {
    let mut depth = 0;
    let mut quote = None;
    let mut loose = false;
    let bytes = cond.as_bytes();
    let mut chars = cond.char_indices();
    while let Some((i, c)) = chars.next() {
        match (quote, c) {
            (Some(_), '\\') => {
                chars.next();
            }
            (Some(q), c) if c == q => quote = None,
            (Some(_), _) => {}
            (None, '"' | '\'') => quote = Some(c),
            (None, '(' | '[') => depth += 1,
            (None, ')' | ']') => depth -= 1,
            (None, '|') if depth == 0 && bytes.get(i + 1) == Some(&b'|') => loose = true,
            (None, '?') if depth == 0 && !kotlin => loose = true,
            (None, '=') if depth == 0 && !kotlin => {
                let before = if i > 0 { bytes[i - 1] } else { b' ' };
                let after = bytes.get(i + 1).copied().unwrap_or(b' ');
                if !matches!(before, b'=' | b'!' | b'<' | b'>') && after != b'=' {
                    loose = true;
                }
            }
            _ => {}
        }
    }
    if loose { format!("({cond})") } else { cond.to_owned() }
}

/// Java's `NestedIfJoinLinesHandler`, Kotlin's `mergeNestedIf`: an `if`
/// (its line from `from` to `left`) whose body is only an `if` without
/// `else`, itself without `else`, as one `if` of both conditions joined
/// with `&&`; the inner body moves out a level, the outer `}` goes.
fn nested_if(text: &str, from: usize, left: usize, next_start: usize, kotlin: bool) -> Option<(Range<usize>, String, usize)> {
    let left_line = &text[from..left];
    let lead = &left_line[..left_line.len() - left_line.trim_start().len()];
    let code = left_line.trim_start();
    let prefix_len = if code.starts_with('}') { code.find("if")? } else { 0 };
    let (prefix, outer) = code.split_at(prefix_len);
    if !prefix.is_empty() && prefix.split_whitespace().collect::<Vec<_>>() != ["}", "else"] {
        return None;
    }
    let (outer_cond, outer_rest) = if_header(outer)?;
    let braced = match outer_rest.trim() {
        "{" => true,
        "" => false,
        _ => return None,
    };
    let next_end = line_end(text, next_start);
    let next_line = &text[next_start..next_end];
    let inner_lead = &next_line[..next_line.len() - next_line.trim_start().len()];
    let (inner_cond, inner_rest) = if_header(next_line.trim_start())?;
    if outer_cond.is_empty() || inner_cond.is_empty() || !inner_lead.starts_with(lead) || inner_lead.len() == lead.len() {
        return None;
    }
    // Where the inner `if` ends: its `}` or its one line.
    let mut inner_end = next_end;
    match inner_rest.trim() {
        "{" => loop {
            if inner_end >= text.len() {
                return None;
            }
            let start = inner_end + 1;
            inner_end = line_end(text, start);
            let line = &text[start..inner_end];
            if line.trim().is_empty() {
                continue;
            }
            let indent = line.len() - line.trim_start().len();
            if indent < inner_lead.len() {
                return None;
            }
            if indent == inner_lead.len() && line.trim_start().starts_with('}') {
                if line.trim() != "}" {
                    return None;
                }
                break;
            }
        },
        "" => return None,
        rest if rest.contains(['{', '}']) || rest.starts_with("else") => return None,
        _ => {}
    }
    let mut end = inner_end;
    let mut after = inner_end;
    if braced {
        if end >= text.len() {
            return None;
        }
        let close = line_end(text, end + 1);
        if text[end + 1..close].trim() != "}" || &text[end + 1..end + 1 + lead.len().min(close - end - 1)] != lead {
            return None;
        }
        end = close;
        after = close;
    }
    // Neither has an `else`.
    if text[after..].split('\n').skip(1).find(|l| !l.trim().is_empty()).is_some_and(|l| l.trim_start().starts_with("else")) {
        return None;
    }
    // The outer `if (` / `if(` as written.
    let keyword = &outer[..outer.find('(')? + 1];
    let first = format!("{lead}{prefix}{keyword}{} && {}){inner_rest}", and_operand(outer_cond, kotlin), and_operand(inner_cond, kotlin));
    let caret = from + lead.len() + prefix.len() + keyword.len() + and_operand(outer_cond, kotlin).len() + 2;
    let mut joined = first;
    if next_end < inner_end {
        // The inner body moves out by the inner `if`'s extra indent.
        let level = inner_lead.len() - lead.len();
        for line in text[next_end + 1..inner_end].split('\n') {
            joined.push('\n');
            let shift = line.len() - line.trim_start().len();
            joined.push_str(&line[shift.min(level)..]);
        }
    }
    Some((from..end, joined, caret))
}

/// A block of one statement that becomes an expression: Kotlin's
/// `fun f(): Int {` / `return 1` / `}` as `fun f(): Int = 1`
/// (`isConvertableToExpressionBody`), Java's `x -> {` / `return y;` / `}`
/// as `x -> y` (`LambdaUtil.extractSingleExpressionFromBody`), whatever
/// follows its `}` kept. The `{` ends at `left` on the line from `from`.
fn expression_body(text: &str, from: usize, left: usize, next_start: usize, syntax: JoinSyntax) -> Option<(Range<usize>, String, usize)> {
    let head = text[from..left].trim_start().strip_suffix('{')?.trim_end();
    let next_end = line_end(text, next_start);
    if next_end >= text.len() {
        return None;
    }
    let statement = text[next_start..next_end].trim();
    if statement.contains(['{', '}']) || statement.contains("//") {
        return None;
    }
    let close_start = next_end + 1;
    let close_line = &text[close_start..line_end(text, close_start)];
    let brace = close_start + close_line.len() - close_line.trim_start().len();
    if !text[brace..].starts_with('}') {
        return None;
    }
    let returned = statement.strip_prefix("return ").map(str::trim);
    if syntax.kotlin {
        let words: Vec<&str> = head.split('(').next()?.split_whitespace().collect();
        let value = returned.filter(|v| !v.is_empty())?;
        if !words.contains(&"fun") || close_line.trim() != "}" || !(head.ends_with(')') || head.contains("):")) {
            return None;
        }
        return Some((left - 1..brace + 1, format!("= {value}"), left + 1));
    }
    if !syntax.java || !head.ends_with("->") {
        return None;
    }
    let expression = match returned {
        Some(value) => value.strip_suffix(';')?.trim_end(),
        None => {
            // A call standing alone (`foo(x);`, `a.b(c);`).
            let call = statement.strip_suffix(';')?;
            let callee = call.split('(').next()?;
            if !call.ends_with(')') || callee.is_empty() || callee.contains([' ', '=']) || ["if", "for", "while", "switch", "synchronized", "throw", "return"].contains(&callee) {
                return None;
            }
            call
        }
    };
    if expression.is_empty() {
        return None;
    }
    Some((left - 1..brace + 1, expression.to_owned(), left - 1))
}

/// Java's `BlockJoinLinesHandler`: `if (x) {` ending at `left` in `text`
/// (its line starting at `from`), one statement on the next line and `}`
/// alone on the one after, as the statement and where the `}` line ends;
/// `if` / `else`, `for` and `while`, unless their braces are forced.
fn unwrap_block(text: &str, from: usize, left: usize, next_start: usize, syntax: JoinSyntax) -> Option<(String, usize)> {
    let head = text[from..left].trim_start().strip_suffix('{')?.trim_end();
    let head = head.strip_prefix('}').map_or(head, str::trim_start);
    let keyword = head.split(|c: char| !c.is_alphanumeric()).next()?;
    // Kotlin: the block after an `else` ending the line (`if (a) b() else {`,
    // `x = if (c) t else {`), and a `do` block.
    let after_else = syntax.kotlin && (head == "else" || head.ends_with(" else"));
    let kind = match keyword {
        "if" | "else" => 0,
        "for" => 1,
        "while" => 2,
        "do" if syntax.kotlin && head == "do" => 2,
        // Kotlin's `when` branch: `1 -> {`.
        _ if syntax.kotlin && head.ends_with("->") => 0,
        _ if after_else => 0,
        _ => return None,
    };
    if syntax.java && syntax.forced_braces[kind] || !matches!(keyword, "else" | "do") && !after_else && !head.ends_with(')') && !head.ends_with("->") {
        return None;
    }
    let next_end = line_end(text, next_start);
    let statement = text[next_start..next_end].trim();
    let ended = if syntax.kotlin { !statement.is_empty() && !statement.contains(';') } else { statement.ends_with(';') };
    // Kotlin merges `if (a) {` / `if (b) …` into one `if`, which this
    // doesn't; an `if` in a loop's or `else`'s block is fine.
    let if_head = keyword == "if" && !after_else || head.ends_with("->");
    let nested_if = syntax.kotlin && if_head && (statement.starts_with("if ") || statement.starts_with("if("));
    if !ended || nested_if || statement.contains(['{', '}']) || statement.starts_with("//") || statement.contains("//") || next_end >= text.len() {
        return None;
    }
    let close_start = next_end + 1;
    let close_end = line_end(text, close_start);
    let close = text[close_start..close_end].trim();
    if close == "}" {
        return Some((statement.to_owned(), close_end));
    }
    // Kotlin: `} else …` after an `if` block, `} while (…)` after `do`.
    let tail = close.strip_prefix('}').map(str::trim_start).filter(|_| syntax.kotlin)?;
    let word = tail.split(|c: char| !c.is_alphanumeric()).next().unwrap_or("");
    if keyword == "do" && word == "while" || keyword == "if" && !after_else && word == "else" {
        return Some((format!("{statement} {tail}"), close_end));
    }
    None
}

/// Java's `DeclarationJoinLinesHandler`: a local declaration without an
/// initializer (`int x;`, `final Map<K, V> m;`) and the assignment to it
/// on the next line (`x = 1;`) as one declaration, `None` when they are
/// not that (the value naming the variable, `==`, more than one name).
fn join_declaration(left: &str, next: &str) -> Option<String> {
    let head = left.trim().strip_suffix(';')?.trim_end();
    // `int x = 0;`: an initializer with no effects gives way to the value
    // assigned right after (IntelliJ's `DeclarationJoinLinesHandler`).
    let head = match head.split_once('=') {
        Some((decl, init)) if is_literal(init.trim()) && !decl.contains(['(', '"', '<']) => decl.trim_end(),
        _ => head,
    };
    let mut depth = 0i32;
    for c in head.chars() {
        match c {
            '<' => depth += 1,
            '>' => depth -= 1,
            ',' if depth == 0 => return None,
            '=' | '(' | ')' | '{' | '}' | '"' | '/' => return None,
            _ => {}
        }
    }
    let words: Vec<&str> = head.split_whitespace().collect();
    let name = *words.last()?;
    let is_word = |c: char| c.is_alphanumeric() || c == '_' || c == '$';
    if words.len() < 2 || !name.chars().all(is_word) || name.starts_with(|c: char| c.is_ascii_digit()) || ["return", "throw", "package", "import", "case", "yield", "break", "continue", "assert", "new"].contains(&words[0]) {
        return None;
    }
    let value = next.trim().strip_prefix(name)?.trim_start().strip_prefix('=')?;
    if value.starts_with('=') {
        return None;
    }
    let value = value.trim_start();
    // A comment after it stays after it.
    let code_len = line_comment_at(value, "//").unwrap_or(value.len());
    let code = value[..code_len].trim_end();
    if !code.ends_with(';') || code.len() < 2 {
        return None;
    }
    let names_it = code.match_indices(name).any(|(i, _)| {
        !code[..i].ends_with(is_word) && !code[..i].ends_with('.') && !code[i + name.len()..].starts_with(is_word)
    });
    if names_it {
        return None;
    }
    Some(format!("{head} = {value}"))
}

/// A literal with no effects: a number, string, character, `null`,
/// `true` or `false`.
fn is_literal(s: &str) -> bool {
    let simple_string = |q: char| s.len() >= 2 && s.starts_with(q) && s.ends_with(q) && !s[1..s.len() - 1].contains([q, '\\']);
    matches!(s, "null" | "true" | "false")
        || simple_string('"')
        || simple_string('\'')
        || s.strip_prefix('-').unwrap_or(s).starts_with(|c: char| c.is_ascii_digit()) && s.chars().skip(1).all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_')
}

/// Java's `DeclarationJoinLinesHandler` for two declarations of the same
/// type (`int a;` / `int b = 2, c;`, locals or fields, the same modifiers
/// and annotations) as one: `int a, b = 2, c;`, the caret where the
/// first one ended. Not `var`, which takes its type from each initializer.
fn merge_declarations(left: &str, next: &str) -> Option<(String, usize)> {
    let left = left.trim();
    let next = next.trim();
    let (left_type, left_vars) = declaration_parts(left.strip_suffix(';')?)?;
    let (next_type, next_vars) = declaration_parts(next.strip_suffix(';')?)?;
    // A block comment between the type and the first name stays with it.
    let (next_type, comment) = match next_type.rfind("/*") {
        Some(i) if next_type.ends_with("*/") => (next_type[..i].trim_end(), Some(&next_type[i..])),
        _ => (next_type, None),
    };
    if left_type != next_type || left_type.split_whitespace().last() == Some("var") {
        return None;
    }
    let head = format!("{left_type} {left_vars}");
    let rest = match comment {
        Some(c) => format!("{c} {next_vars}"),
        None => next_vars.to_owned(),
    };
    Some((format!("{head}, {rest};"), head.len()))
}

/// A declaration's type (with its modifiers and annotations) and its
/// variables, split before the first variable's name.
fn declaration_parts(code: &str) -> Option<(&str, &str)> {
    if code.contains("//") || code.contains(['(', '{', '}']) && code.find('=').is_none_or(|eq| code[..eq].contains(['(', '{', '}'])) {
        return None;
    }
    let is_word = |c: char| c.is_alphanumeric() || c == '_' || c == '$';
    // The first name: the word before the first `=` or `,` at the top
    // level, or the last word.
    let mut depth = 0i32;
    let mut stop = code.len();
    for (i, c) in code.char_indices() {
        match c {
            '<' => depth += 1,
            '>' => depth -= 1,
            '=' | ',' if depth == 0 => {
                stop = i;
                break;
            }
            _ => {}
        }
    }
    let before = code[..stop].trim_end();
    let name_start = before.trim_end_matches(is_word).len();
    let name = &before[name_start..];
    let ty = before[..name_start].trim_end();
    let words: Vec<&str> = ty.split_whitespace().collect();
    let keywords = ["return", "throw", "package", "import", "case", "yield", "break", "continue", "assert", "new", "else", "default"];
    if name.is_empty() || name.starts_with(|c: char| c.is_ascii_digit()) || words.is_empty() || keywords.contains(&words[0]) || !ty.ends_with(|c: char| is_word(c) || c == '>' || c == ']' || c == '/') {
        return None;
    }
    Some((ty, &code[name_start..]))
}

/// Two switch labels, `case 0:` / `case 1:`, as one: `case 0, 1:`.
fn merge_case_labels(left: &str, next: &str) -> Option<(String, usize)> {
    // The last label on the line (`default: case 0:` joins on `case 0`).
    let line = left.trim();
    let at = line.rmatch_indices("case ").map(|(i, _)| i).find(|&i| line[..i].trim_end().is_empty() || line[..i].trim_end().ends_with(':'))?;
    let (before, left) = (&line[..at], line[at..].strip_prefix("case ")?.strip_suffix(':')?.trim_end());
    let next = next.trim().strip_prefix("case")?.strip_suffix(':')?.trim();
    if left.contains("->") || next.contains("->") || left.contains(':') || next.contains(':') || next.is_empty() {
        return None;
    }
    let head = format!("{before}case {left},");
    let joined = format!("{head} {next}:");
    Some((joined, head.len()))
}

/// The end of every line `sel` covers, IntelliJ's
/// `AddCaretPerSelectedLineAction`: a selection ending at the start of a
/// later line leaves that line out.
pub fn line_ends_in(text: &str, sel: Range<usize>) -> Vec<usize> {
    let first = line_start(text, sel.start);
    let last = if sel.end > first && line_start(text, sel.end) == sel.end { sel.end - 1 } else { line_end(text, sel.end) };
    let mut ends = Vec::new();
    let mut at = first;
    loop {
        let end = line_end(text, at);
        ends.push(end);
        if end >= last || end >= text.len() {
            return ends;
        }
        at = end + 1;
    }
}

/// Delete Line (Ctrl+Y) at every caret, as IntelliJ's `DeleteLineAction`:
/// each selection's lines go with their line break (the last line takes
/// the one before it; a selection ending at a line's start leaves that
/// line), carets whose ranges overlap or touch delete once, and each caret
/// keeps its column on the line that takes the deleted lines' place.
/// `lines(start, end)` widens a range of offsets to the whole lines it
/// covers (folded code with its lines), without the last line break.
/// `carets` are each selection with its caret; returns the new text and
/// the carets.
pub fn delete_lines(text: &str, carets: &[(Range<usize>, usize)], lines: impl Fn(usize, usize) -> Range<usize>) -> (String, Vec<usize>) {
    // `getRangeToDelete` for each caret, with its column.
    let mut ranges: Vec<(Range<usize>, usize)> = carets
        .iter()
        .map(|(sel, caret)| {
            let end = if sel.end > sel.start && sel.end > 0 { sel.end - 1 } else { sel.end };
            let covered = lines(sel.start, end.max(sel.start));
            let (mut start, mut end) = (covered.start, covered.end);
            if end < text.len() {
                end += 1;
            } else if start > 0 {
                start -= 1;
            }
            let column = text[line_start(text, *caret)..*caret].chars().count();
            (start..end, column)
        })
        .collect();
    ranges.sort_by_key(|(r, _)| r.start);
    // Overlapping or touching ranges delete as one.
    let mut groups: Vec<(Range<usize>, Vec<usize>)> = Vec::new();
    for (range, column) in ranges {
        match groups.last_mut() {
            Some((last, columns)) if range.start <= last.end => {
                last.end = last.end.max(range.end);
                columns.push(column);
            }
            _ => groups.push((range, vec![column])),
        }
    }
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    let mut starts = Vec::with_capacity(groups.len());
    for (range, _) in &groups {
        out.push_str(&text[at..range.start]);
        starts.push(out.len());
        at = range.end;
    }
    out.push_str(&text[at..]);
    let mut carets = Vec::new();
    for ((_, columns), start) in groups.iter().zip(starts) {
        let line = line_start(&out, start);
        let end = line_end(&out, start);
        for &column in columns {
            carets.push(out[line..end].char_indices().nth(column).map_or(end, |(i, _)| line + i));
        }
    }
    (out, carets)
}

/// What Toggle Case changes at a caret: the selection, or the word at the
/// caret (`selectWordAtCaret`).
pub fn toggle_case_range(text: &str, sel: Range<usize>) -> Range<usize> {
    if !sel.is_empty() {
        return sel;
    }
    let is_word = |c: char| c.is_alphanumeric() || c == '_';
    let start = text[..sel.start].char_indices().rev().take_while(|(_, c)| is_word(*c)).last().map_or(sel.start, |(i, _)| i);
    let end = text[sel.start..].char_indices().find(|(_, c)| !is_word(*c)).map_or(text.len(), |(i, _)| sel.start + i);
    start..end
}

/// Toggle Case's direction for all the carets at once, as IntelliJ's
/// `ToggleCaseAction`: lower case when any of their text has an upper-case
/// letter, else upper case.
pub fn toggle_to_lower(text: &str, ranges: impl IntoIterator<Item = Range<usize>>) -> bool {
    ranges.into_iter().any(|r| text[r.clone()].chars().any(|c| c.to_lowercase().ne(std::iter::once(c))))
}

/// Ctrl+Shift+U at one caret ([`toggle_case_range`]): its text in lower or
/// upper case, the word left selected. The escapes inside `strings` (string
/// literals with escapes, as the highlighter's `VALID_STRING_ESCAPE_TOKEN`s:
/// `\n`, `\u00e9`) keep their case.
pub fn toggle_case(text: &str, sel: Range<usize>, lower: bool, strings: &[Range<usize>]) -> Edited {
    let range = toggle_case_range(text, sel);
    let convert = |s: &str| if lower { s.to_lowercase() } else { s.to_uppercase() };
    let mut changed = String::with_capacity(range.len());
    let mut at = range.start;
    for escape in string_escapes(text, strings, range.clone()) {
        changed.push_str(&convert(&text[at..escape.start]));
        changed.push_str(&text[escape.clone()]);
        at = escape.end;
    }
    changed.push_str(&convert(&text[at..range.end]));
    let mut out = text.to_owned();
    out.replace_range(range.clone(), &changed);
    Edited { text: out, selection: range.start..range.start + changed.len() }
}

/// The escape sequences (`\x`, `\uXXXX`) of the `strings` within `range`,
/// clipped to it.
fn string_escapes(text: &str, strings: &[Range<usize>], range: Range<usize>) -> Vec<Range<usize>> {
    let b = text.as_bytes();
    let mut out = Vec::new();
    for s in strings.iter().filter(|s| s.start < range.end && range.start < s.end) {
        let mut i = s.start;
        while i < s.end {
            if b[i] != b'\\' || i + 1 >= s.end {
                i += 1;
                continue;
            }
            let hex = |n: usize| b.get(n).is_some_and(u8::is_ascii_hexdigit);
            let len = if b[i + 1] == b'u' && (i + 2..i + 6).all(hex) { 6 } else { 1 + text[i + 1..].chars().next().map_or(1, char::len_utf8) };
            let end = (i + len).min(s.end);
            if i < range.end && range.start < end {
                out.push(i.max(range.start)..end.min(range.end));
            }
            i = end;
        }
    }
    out
}

/// Whether Sort Lines / Reverse Lines would change anything: their lines
/// (see [`permute_lines`]) are at least two, IntelliJ's
/// `AbstractPermuteLinesHandler.isEnabledForCaret`. Takes the text's length
/// and its `(row, column)` at an offset, so the menu can ask without copying
/// the text.
pub fn permutes_lines(sel: Range<usize>, len: usize, point: impl Fn(usize) -> (usize, usize)) -> bool {
    let (from, to) = if sel.is_empty() { (0, len) } else { (sel.start, sel.end) };
    let first = point(from).0;
    let (mut last, column) = point(to);
    if to > from && column == 0 && last > first {
        // Ends at a line's start: up to the line before.
        last -= 1;
    }
    last > first
}

/// Edit › Sort Lines and Reverse Lines, as IntelliJ's
/// `AbstractPermuteLinesHandler`: the selected lines (the whole text without
/// a selection; a selection ending at a line's start leaves that line out),
/// at least two of them, sorted (`Arrays.parallelSort`, by code point here)
/// or reversed. A selection then covers the lines and their last line break;
/// a caret moves with its line.
pub fn permute_lines(text: &str, sel: Range<usize>, reverse: bool) -> Option<Edited> {
    let (from, to) = if sel.is_empty() { (0, text.len()) } else { (sel.start, sel.end) };
    let start = line_start(text, from);
    let mut end = line_end(text, to);
    if to > start && line_start(text, to) == to {
        // Ends at a line's start: up to the line before.
        end = to - 1;
    }
    let lines: Vec<&str> = text[start..end].split('\n').collect();
    if lines.len() < 2 {
        return None;
    }
    let mut order: Vec<usize> = (0..lines.len()).collect();
    if reverse {
        order.reverse();
    } else {
        order.sort_by(|&a, &b| lines[a].cmp(lines[b]));
    }
    let content = order.iter().map(|&i| lines[i]).collect::<Vec<_>>().join("\n");
    let mut out = String::with_capacity(text.len());
    out.push_str(&text[..start]);
    out.push_str(&content);
    out.push_str(&text[end..]);
    let selection = if !sel.is_empty() {
        let after = if end < text.len() { end + 1 } else { end };
        start..after
    } else if sel.start <= end {
        // The caret's line and column in its new place.
        let line = text[start..sel.start].matches('\n').count();
        let column = sel.start - line_start(text, sel.start);
        let moved = order.iter().position(|&i| i == line).unwrap_or(line);
        let at = start + order[..moved].iter().map(|&i| lines[i].len() + 1).sum::<usize>() + column;
        at..at
    } else {
        sel
    };
    Some(Edited { text: out, selection })
}

/// The character before `at`, as its offset.
fn previous_char(text: &str, at: usize) -> Option<usize> {
    text[..at].chars().next_back().map(|c| at - c.len_utf8())
}

/// Edit › Transpose, as IntelliJ's `TransposeAction`. With no selection
/// anywhere, each caret swaps the characters around it and moves past both;
/// at a line's end it swaps the two before it and stays (line breaks are
/// characters too). With a selection at every one of several carets, the
/// selected texts rotate: each takes the one before it, the first the last.
/// Anything else does nothing. The selections come back in their order.
pub fn transpose(text: &str, selections: &[Range<usize>]) -> Option<(String, Vec<Range<usize>>)> {
    let mut order: Vec<usize> = (0..selections.len()).collect();
    order.sort_by_key(|&i| selections[i].start);
    if selections.iter().all(|s| s.is_empty()) {
        let mut out = text.to_owned();
        let mut carets: Vec<usize> = selections.iter().map(|s| s.start).collect();
        let mut changed = false;
        // Every swap keeps the text's length, so the other carets stay put.
        for i in order {
            let at = carets[i];
            let Some(before) = previous_char(&out, at) else { continue };
            if at < line_end(&out, at) {
                let after = at + out[at..].chars().next().map_or(0, char::len_utf8);
                let swapped = format!("{}{}", &out[at..after], &out[before..at]);
                out.replace_range(before..after, &swapped);
                carets[i] = after;
                changed = true;
            } else if let Some(first) = previous_char(&out, before) {
                let swapped = format!("{}{}", &out[before..at], &out[first..before]);
                out.replace_range(first..at, &swapped);
                changed = true;
            }
        }
        return changed.then(|| (out, carets.into_iter().map(|c| c..c).collect()));
    }
    if selections.len() < 2 || selections.iter().any(|s| s.is_empty()) {
        return None;
    }
    let texts: Vec<&str> = order.iter().map(|&i| &text[selections[i].clone()]).collect();
    let mut out = String::with_capacity(text.len());
    let mut ranges = vec![0..0; selections.len()];
    let mut copied = 0;
    for (k, &i) in order.iter().enumerate() {
        let sel = &selections[i];
        out.push_str(&text[copied..sel.start]);
        let moved = texts[(k + texts.len() - 1) % texts.len()];
        ranges[i] = out.len()..out.len() + moved.len();
        out.push_str(moved);
        copied = sel.end;
    }
    out.push_str(&text[copied..]);
    Some((out, ranges))
}

#[cfg(test)]
mod tests {
    #[test]
    fn documents_hold_lf_and_files_keep_their_separators() {
        use super::{crlf_of, into_lf, with_separators};
        assert_eq!(crlf_of("a\r\nb\n"), Some(true));
        assert_eq!(crlf_of("\nb\r\n"), Some(false));
        assert_eq!(crlf_of("one line"), None);
        assert_eq!(into_lf("a\r\nb\rc\n".into()), "a\nb\rc\n");
        // A break typed or pasted into a CRLF file is written as CRLF.
        assert_eq!(with_separators("a\nb\r\nc\n", true), "a\r\nb\r\nc\r\n");
        assert_eq!(with_separators("a\nb\n", false), "a\nb\n");
    }

    fn check_reformat_edit(old: &str, lf: &str, expected: &str) {
        let (before, separators) = super::ReformatSeparators::normalize(old.to_owned());
        for caret in lf.char_indices().map(|(at, _)| at).chain([lf.len()]) {
            let (range, replacement, cursor) = separators.edit(&before, lf, caret);
            for at in [range.start, range.end] {
                assert!(!(old[..at].ends_with('\r') && old[at..].starts_with('\n')));
            }
            let mut result = old.to_owned();
            result.replace_range(range.clone(), &replacement);
            assert_eq!(result, expected);
            assert_eq!(result[..cursor].replace("\r\n", "\n"), lf[..caret]);
            assert!(!(result[..cursor].ends_with('\r') && result[cursor..].starts_with('\n')));
            // Undo the one replacement and verify the original bytes.
            result.replace_range(range.start..range.start + replacement.len(), &old[range]);
            assert_eq!(result, old);
        }
        assert_eq!(super::ReformatSeparators::normalize(expected.to_owned()).0, lf);
    }

    #[test]
    fn reformat_edit_preserves_separators_and_utf8_carets() {
        check_reformat_edit("class A {\r\nint x=1;\r\n}\r\n", "class A {\n    int x = 1;\n}\n", "class A {\r\n    int x = 1;\r\n}\r\n");
        check_reformat_edit("a\r\nb\r\nc", "a\nc", "a\r\nc");
        check_reformat_edit("a\r\nb", "a\n\nb", "a\r\n\r\nb");
        check_reformat_edit("a\nb\n", "a\nx\nb\n", "a\nx\nb\n");
        check_reformat_edit("甲\r\né中\r\n末", "甲\nê文\n末", "甲\r\nê文\r\n末");
        check_reformat_edit("é\r\n", "ĩ\n", "ĩ\r\n");
    }

    #[test]
    fn reformat_edit_keeps_unselected_lines_and_mixed_endings() {
        let demo = "public interface Foo extends Bar1,\n        Bar2,\n        Bar3,\n        Bar5 {\n}\r\n";
        check_reformat_edit(demo, &demo.replace("\r\n", "\n"), demo);
        check_reformat_edit("a\n  b\r\nc\n", "a\nb\nc\n", "a\nb\r\nc\n");
        check_reformat_edit("a\r\nb\nc\r\nd", "a\nB\nC\nd", "a\r\nB\nC\r\nd");
        check_reformat_edit("a\r\nb\nc", "a\nb\nz\nc", "a\r\nb\nz\r\nc");
    }

    #[test]
    fn reformat_edit_of_a_selected_java_line_preserves_file_bytes() {
        use crate::domain::{imports::ImportStyle, reformat::reformat};
        let original = "class 示例 {\r\nint x=1;\r\nint y=2;\r\n}\r\n";
        let (lf, _) = super::ReformatSeparators::normalize(original.to_owned());
        let formatted = reformat(ImportStyle::Java, &lf, Some(1..2));
        check_reformat_edit(original, &formatted, "class 示例 {\r\n    int x = 1;\r\nint y=2;\r\n}\r\n");
        assert_eq!(reformat(ImportStyle::Java, &formatted, Some(1..2)), formatted);
    }

    #[test]
    fn transposes_like_intellij() {
        use super::transpose;
        // Around the caret, which moves past both.
        assert_eq!(transpose("abcd", &[1..1]), Some(("bacd".into(), vec![2..2])));
        assert_eq!(transpose("aé b", &[1..1]), Some(("éa b".into(), vec![3..3])));
        // At a line's end: the two before it, the caret stays.
        assert_eq!(transpose("abc\nd", &[3..3]), Some(("acb\nd".into(), vec![3..3])));
        // A line's start swaps with the line break before it.
        assert_eq!(transpose("ab\ncd", &[3..3]), Some(("abc\nd".into(), vec![4..4])));
        // Nothing before the caret.
        assert_eq!(transpose("ab", &[0..0]), None);
        assert_eq!(transpose("a", &[1..1]), None);
        // Several carets.
        assert_eq!(transpose("ab cd", &[1..1, 4..4]), Some(("ba dc".into(), vec![2..2, 5..5])));
        // Selections rotate: each takes the one before it's text.
        assert_eq!(transpose("one, two, three", &[10..15, 0..3, 5..8]), Some(("three, one, two".into(), vec![12..15, 0..5, 7..10])));
        // One selection, or carets with and without one: nothing.
        assert_eq!(transpose("ab", &[0..1]), None);
        assert_eq!(transpose("ab cd", &[0..1, 4..4]), None);
    }


    #[test]
    fn permutes_lines_agrees_with_permute_lines() {
        use super::{permute_lines, permutes_lines};
        let texts = ["", "a", "a\n", "a\nb", "a\nb\n", "b\na\n\n", "x\n\n", "ab\ncd\nef"];
        for text in texts {
            let point = |offset: usize| {
                let row = text[..offset].matches('\n').count();
                (row, offset - text[..offset].rfind('\n').map_or(0, |i| i + 1))
            };
            for start in 0..=text.len() {
                for end in start..=text.len() {
                    let expected = permute_lines(text, start..end, true).is_some();
                    assert_eq!(permutes_lines(start..end, text.len(), point), expected, "{text:?} {start}..{end}");
                }
            }
        }
    }

    #[test]
    fn sorts_and_reverses_lines_like_intellij() {
        use super::{Edited, permute_lines};
        // No selection: the whole text but the empty last line; the caret
        // goes with its line.
        let text = "c\nb2\na\n";
        assert_eq!(permute_lines(text, 3..3, false), Some(Edited { text: "a\nb2\nc\n".into(), selection: 3..3 }));
        assert_eq!(permute_lines(text, 0..0, false), Some(Edited { text: "a\nb2\nc\n".into(), selection: 5..5 }));
        assert_eq!(permute_lines(text, 0..0, true), Some(Edited { text: "a\nb2\nc\n".into(), selection: 5..5 }));
        // A caret on the trailing empty line stays.
        assert_eq!(permute_lines(text, 7..7, false).unwrap().selection, 7..7);
        // A selection: from its first line to its last, the line it ends at
        // the start of left out; the selection covers the lines after.
        let text = "z\nc\nb\na\ny\n";
        assert_eq!(permute_lines(text, 3..8, false), Some(Edited { text: "z\na\nb\nc\ny\n".into(), selection: 2..8 }));
        assert_eq!(permute_lines(text, 2..5, true), Some(Edited { text: "z\nb\nc\na\ny\n".into(), selection: 2..6 }));
        // Fewer than two lines: nothing to do.
        assert_eq!(permute_lines("b a\n", 0..0, false), None);
        assert_eq!(permute_lines(text, 2..3, false), None);
        // No line break at the end.
        assert_eq!(permute_lines("b\na", 0..3, false), Some(Edited { text: "a\nb".into(), selection: 0..3 }));
    }

    #[test]
    fn duplicates_at_every_caret() {
        let text = "a\nb\nc\n";
        let (out, sels) = super::each(text, &[2..2, 0..0], true, |t, s| Some(super::duplicate(t, s))).unwrap();
        assert_eq!(out, "a\na\nb\nb\nc\n");
        assert_eq!(sels, vec![6..6, 2..2]);
        // Two carets on one line copy it once.
        let (out, sels) = super::each(text, &[0..0, 1..1], true, |t, s| Some(super::duplicate(t, s))).unwrap();
        assert_eq!(out, "a\na\nb\nc\n");
        assert_eq!(sels, vec![3..3]);
    }

    #[test]
    fn moves_carets_as_a_block() {
        let text = "a\nb\nc\nd";
        let up = |t: &str, s| super::move_lines(t, s, true);
        let (out, sels) = super::each_move(text, &[4..4, 2..2], true, up).unwrap();
        assert_eq!(out, "b\nc\na\nd");
        assert_eq!(sels, vec![2..2, 0..0]);
        let down = |t: &str, s| super::move_lines(t, s, false);
        let (out, sels) = super::each_move(text, &[2..2, 4..4], false, down).unwrap();
        assert_eq!(out, "a\nd\nb\nc");
        assert_eq!(sels, vec![4..4, 6..6]);
        // One caret at the top: nothing moves.
        assert_eq!(super::each_move(text, &[0..0, 4..4], true, up), None);
    }

    #[test]
    fn joins_at_every_caret() {
        let text = "a\n  b\nc\n  d\n";
        let (out, _) = super::each(text, &[0..0, 7..7], true, super::join_lines).unwrap();
        assert_eq!(out, "a b\nc d\n");
    }

    #[test]
    fn cuts_to_line_ends() {
        // IntelliJ's multiCaret/EditorCutLineEnd: the selection is left
        // out, each caret cuts from where it is.
        let (clip, out, carets) = super::cut_line_ends("line1\nline2", &[2, 10]).unwrap();
        assert_eq!((clip.as_str(), out.as_str(), carets), ("ne1\n2", "li\nline", vec![2, 7]));
        // Only blanks left, or at the line's end: the line break goes too.
        assert_eq!(super::cut_line_ends("a  \nb", &[1]).unwrap().1, "ab");
        assert_eq!(super::cut_line_ends("a\nb", &[1]).unwrap(), ("\n".into(), "ab".into(), vec![1]));
        // Not at the end of the text.
        assert_eq!(super::cut_line_ends("a\nb  ", &[3]).unwrap().1, "a\nb");
        assert_eq!(super::cut_line_ends("a\nb", &[3]), None);
        // Two carets on a line cut the line's rest once.
        let (clip, out, carets) = super::cut_line_ends("abcd\nx", &[1, 3]).unwrap();
        assert_eq!((clip.as_str(), out.as_str(), carets), ("bcd\nd", "a\nx", vec![1, 1]));
    }

    #[test]
    fn joins_from_the_first_caret_as_intellij() {
        // IntelliJ's multiCaret/EditorJoinLines: a selection within a line
        // joins nothing, one across lines stays selected, and the caret on
        // a line the selection joined joins it again.
        let text = "line1\nline2\nline3\nline4\nline5\nline6\nline7";
        let (out, sels) = super::each_join(text, &[3..3, 12..17, 20..26, 28..28], super::join_lines).unwrap();
        assert_eq!(out, "line1 line2\nline3\nline4 line5 line6\nline7");
        assert_eq!(sels, vec![5..5, 12..17, 20..26, 29..29]);
        // Two carets on a line join twice.
        let (out, sels) = super::each_join("a\nb\nc", &[0..0, 1..1], super::join_lines).unwrap();
        assert_eq!(out, "a b c");
        assert_eq!(sels, vec![1..1, 3..3]);
        assert_eq!(super::each_join("a b\nc", &[0..1, 2..3], super::join_lines), None);
    }

    #[test]
    fn keeps_offsets_around_a_change() {
        let map = super::offset_map("ab\n  cd", "ab cd");
        assert_eq!((map(1), map(2), map(4), map(6), map(7)), (1, 2, 2, 4, 5));
        let map = super::offset_map("é\nè", "é è");
        assert_eq!((map(2), map(3), map(5)), (2, 3, 5));
    }

    #[test]
    fn comments_every_caret_line() {
        let text = "a\nb\nc\n";
        let style = super::LineComments::default();
        let (out, _) = super::each(text, &[0..0, 4..4], true, |t, s| Some(super::toggle_line_comment(t, s, Some("//"), None, style))).unwrap();
        assert_eq!(out, "//a\nb\n//c\n");
    }

    use super::*;

    #[test]
    fn duplicates() {
        assert_eq!(duplicate("a\nbc\nd", 3..3), Edited { text: "a\nbc\nbc\nd".into(), selection: 6..6 });
        assert_eq!(duplicate("abc", 1..2), Edited { text: "abbc".into(), selection: 2..3 });
        assert_eq!(duplicate("x", 1..1).text, "x\nx");
        // A folded `f() {...}` as one visual line: all of it, the caret along.
        assert_eq!(duplicate_lines("a\nf() {\n  x\n}\nb", 4..4, 2..13), Edited { text: "a\nf() {\n  x\n}\nf() {\n  x\n}\nb".into(), selection: 16..16 });
        assert_eq!(duplicate_lines("f() {\n  x\n}", 11..11, 0..11).text, "f() {\n  x\n}\nf() {\n  x\n}");
    }

    #[test]
    fn line_comments() {
        let text = "fun a() {\n    b()\n}\n";
        let one = toggle_line_comment(text, 14..14, Some("//"), None, LineComments::default());
        assert_eq!(one.text, "fun a() {\n//    b()\n}\n");
        // The caret on the next line (its column clamped to the line).
        assert!(one.text[line_start(&one.text, one.selection.start)..].starts_with('}'));
        let back = toggle_line_comment(&one.text, 10..10, Some("//"), None, LineComments::default());
        assert_eq!(back.text, text);
        let all = toggle_line_comment(text, 0..text.len() - 1, Some("//"), None, LineComments::default());
        assert_eq!(all.text, "//fun a() {\n//    b()\n//}\n");
        let xml = toggle_line_comment("  <a/>\n", 3..3, None, Some(("<!--", "-->")), LineComments::default());
        assert_eq!(xml.text, "  <!-- <a/> -->\n");
        assert_eq!(toggle_line_comment(&xml.text, 3..3, None, Some(("<!--", "-->")), LineComments::default()).text, "  <a/>\n");
    }

    #[test]
    fn line_comments_on_blank_lines() {
        // Blank lines in the block get the `//` too, at the code's indent
        // and without the space, and come back empty.
        let style = LineComments { first_column: false, add_space: true };
        let text = "class A {\n    int a;\n\n    int b;\n}\n";
        let (s, e) = (text.find("    int a").unwrap(), text.find("int b;").unwrap() + 6);
        let on = toggle_line_comment(text, s..e, Some("//"), None, style);
        assert_eq!(on.text, "class A {\n    // int a;\n    //\n    // int b;\n}\n");
        assert_eq!(toggle_line_comment(&on.text, on.selection.clone(), Some("//"), None, style).text, text);
        // At the first column, and with tabs before the spaces.
        let first = toggle_line_comment(text, s..e, Some("//"), None, LineComments::default());
        assert_eq!(first.text, "class A {\n//    int a;\n//\n//    int b;\n}\n");
        let tabs = "\t   a,\n\n\t   b\n";
        assert_eq!(toggle_line_comment(tabs, 0..tabs.len() - 1, Some("//"), None, LineComments { first_column: false, add_space: false }).text, "\t   //a,\n\t   //\n\t   //b\n");
        // The caret on a blank line comments it.
        assert_eq!(toggle_line_comment("a\n\nb\n", 2..2, Some("//"), None, LineComments::default()).text, "a\n//\nb\n");
    }

    #[test]
    fn line_comments_at_the_indent_with_a_space() {
        let style = LineComments { first_column: false, add_space: true };
        let text = "fun a() {\n    b()\n        c()\n}\n";
        let both = toggle_line_comment(text, 14..26, Some("//"), None, style);
        assert_eq!(both.text, "fun a() {\n    // b()\n    //     c()\n}\n");
        assert_eq!(toggle_line_comment(&both.text, both.selection.clone(), Some("//"), None, style).text, text);
    }

    #[test]
    fn block_comments() {
        let e = toggle_block_comment("a b c", 2..3, ("/*", "*/"));
        assert_eq!(e.text, "a /*b*/ c");
        assert_eq!(toggle_block_comment(&e.text, e.selection.clone(), ("/*", "*/")).text, "a b c");
    }

    #[test]
    fn block_comments_after_intellij() {
        let b = ("/*", "*/");
        // Nothing selected: an empty comment, the caret inside it.
        let e = toggle_block_comment("a b", 2..2, b);
        assert_eq!(e, Edited { text: "a /**/b".into(), selection: 4..4 });
        // The caret in a comment takes it out.
        let e = toggle_block_comment("a /*b*/ c", 5..5, b);
        assert_eq!(e, Edited { text: "a b c".into(), selection: 3..3 });
        assert_eq!(toggle_block_comment("a /*b*/ c", 8..8, b).text, "a /*b*/ /**/c");
        // Whole lines: the markers on lines of their own, at the code's indent.
        let text = "{\n    a();\n      b();\n}\n";
        let e = toggle_block_comment(text, 2..22, b);
        assert_eq!(e.text, "{\n    /*\n    a();\n      b();\n    */\n}\n");
        assert_eq!(toggle_block_comment(&e.text, e.selection.clone(), b).text, text);
        // Comments already selected stay as they are rather than nest.
        let e = toggle_block_comment("x a /*b*/ c y", 2..11, b);
        assert_eq!(e.text, "x /*a *//*b*//* c*/ y");
        // A selection of comments only loses all of them.
        assert_eq!(toggle_block_comment("/*a*/ /*b*/", 0..11, b).text, "a b");
    }

    #[test]
    fn moves_lines() {
        let text = "one\ntwo\nthree";
        let down = move_lines(text, 1..1, false).unwrap();
        assert_eq!(down, Edited { text: "two\none\nthree".into(), selection: 5..5 });
        let up = move_lines(text, 9..9, true).unwrap();
        assert_eq!(up.text, "one\nthree\ntwo");
        assert_eq!(up.selection, 5..5);
        assert!(move_lines(text, 0..0, true).is_none());
        assert!(move_lines(text, 9..9, false).is_none());
        assert_eq!(move_lines(text, 0..7, false).unwrap().text, "three\none\ntwo");
    }

    #[test]
    fn joins_lines() {
        assert_eq!(join_lines("val a =\n    1 + 2\nx", 2..2).unwrap(), Edited { text: "val a = 1 + 2\nx".into(), selection: 7..7 });
        assert_eq!(join_lines("foo(\n  a\n)", 0..0).unwrap().text, "foo(a\n)");
        assert!(join_lines("last", 1..1).is_none());
    }

    #[test]
    fn joins_comments_and_declarations() {
        let java = JoinSyntax { line_comment: Some("//"), stars: true, java: true, forced_braces: [false; 3], kotlin: false };
        let join = |text: &str, at: usize| join_lines_in(text, at..at, java).unwrap();
        assert_eq!(join("    // a\n    // b\nx", 4), Edited { text: "    // a b\nx".into(), selection: 8..8 });
        assert_eq!(join("foo(); // a\n// b", 0).text, "foo(); // a b");
        assert_eq!(join("/**\n * a\n */", 0).text, "/** a\n */");
        assert_eq!(join("/** a\n * b */", 0).text, "/** a b */");
        assert_eq!(join("/* a\n */", 0).text, "/* a */");
        // A `//` in a string is not a comment.
        assert_eq!(join("s = \"//\";\n// b", 0).text, "s = \"//\"; // b");
        assert_eq!(join("    int x;\n    x = 1;\ny", 6), Edited { text: "    int x = 1;\ny".into(), selection: 14..14 });
        assert_eq!(join("final Map<K, V> m;\nm = new HashMap<>();", 0).text, "final Map<K, V> m = new HashMap<>();");
        assert_eq!(join("int x;\nx = x + 1;", 0).text, "int x; x = x + 1;");
        assert_eq!(join("int x;\nx == 1;", 0).text, "int x; x == 1;");
        assert_eq!(join("int x, y;\nx = 1;", 0).text, "int x, y; x = 1;");
        assert_eq!(join("return x;\nx = 1;", 0).text, "return x; x = 1;");
        assert_eq!(join("s = \"a\" +\n    \"b\";", 0), Edited { text: "s = \"ab\";".into(), selection: 6..6 });
        assert_eq!(join("s = \"a\"\n    + \"b\";", 0).text, "s = \"ab\";");
        assert_eq!(join("s = \"a\\\"\" +\n\"b\";", 0).text, "s = \"a\\\"b\";");
        assert_eq!(join("s = x +\n\"b\";", 0).text, "s = x + \"b\";");
        assert_eq!(join("    if (x) {\n        foo();\n    }\n", 4), Edited { text: "    if (x) foo();\n".into(), selection: 11..11 });
        assert_eq!(join("} else {\n    foo();\n}", 0).text, "} else foo();");
        assert_eq!(join("for (A a : as) {\n    foo(a);\n}", 0).text, "for (A a : as) foo(a);");
        assert_eq!(join("if (x) {\n    foo();\n    bar();\n}", 0).text, "if (x) { foo();\n    bar();\n}");
        assert_eq!(join("void f() {\n    foo();\n}", 0).text, "void f() { foo();\n}");
        let forced = JoinSyntax { forced_braces: [true, false, false], ..java };
        assert_eq!(join_lines_in("if (x) {\n    foo();\n}", 0..0, forced).unwrap().text, "if (x) { foo();\n}");
        let kotlin = JoinSyntax { line_comment: Some("//"), stars: true, java: false, forced_braces: [false; 3], kotlin: true };
        let kt = |text: &str, at: usize| join_lines_in(text, at..at, kotlin).unwrap();
        assert_eq!(kt("    val x: Int\n    x = 1\ny", 6), Edited { text: "    val x: Int = 1\ny".into(), selection: 4..4 });
        assert_eq!(kt("var s: String\ns = \"a\"", 0).text, "var s: String = \"a\"");
        assert_eq!(kt("val x = 1\nx = 2", 0).text, "val x = 1; x = 2");
        assert_eq!(kt("val s = \"a\" +\n    \"b\"", 0).text, "val s = \"ab\"");
        assert_eq!(kt("    if (x) {\n        foo()\n    }\n", 4), Edited { text: "    if (x) foo()\n".into(), selection: 11..11 });
        assert_eq!(kt("when (x) {\n    1 -> {\n        foo()\n    }\n}", 11).text, "when (x) {\n    1 -> foo()\n}");
        assert_eq!(kt("if (a) {\n    if (b) foo()\n}", 0).text, "if (a && b) foo()");
        assert_eq!(kt("fun f() {\n    foo()\n    bar()\n}", 10), Edited { text: "fun f() {\n    foo(); bar()\n}".into(), selection: 20..20 });
        assert_eq!(kt("fun f() {\n    foo()\n        .bar()\n}", 10).text, "fun f() {\n    foo().bar()\n}");
        assert_eq!(kt("fun f() {\n    foo(a,\n        b)\n}", 10).text, "fun f() {\n    foo(a, b)\n}");
        assert_eq!(kt("class A {\n    fun a() = 1\n    fun b() = 2\n}", 10).text, "class A {\n    fun a() = 1 fun b() = 2\n}");
        assert_eq!(kt("class A {\n    val a = 1\n    val b = 2\n}", 10).text, "class A {\n    val a = 1; val b = 2\n}");
        assert_eq!(kt("fun f() {\n    foo() // x\n    bar()\n}", 10).text, "fun f() {\n    foo(); /* x */ bar()\n}");
        assert_eq!(kt("fun f() {\n    /*0*/a() /*1*/ /*2*/\nb()  // 4\n}", 10).text, "fun f() {\n    /*0*/a(); /*1*/ /*2*/ b()  // 4\n}");
        assert_eq!(kt("fun f() {\n    if (a) foo()\n    else bar()\n}", 10).text, "fun f() {\n    if (a) foo() else bar()\n}");
        assert_eq!(kt("    fun f(): Int {\n        return 1\n    }\n", 4), Edited { text: "    fun f(): Int = 1\n".into(), selection: 19..19 });
        assert_eq!(kt("fun f(a: Int) {\n    return a + 1\n}", 0).text, "fun f(a: Int) = a + 1");
        assert_eq!(kt("fun f() {\n    return\n}", 0).text, "fun f() { return\n}");
        assert_eq!(kt("fun f() {\n    foo()\n}", 0).text, "fun f() { foo()\n}");
        assert_eq!(join("list.map(x -> {\n    return x + 1;\n});", 0), Edited { text: "list.map(x -> x + 1);".into(), selection: 14..14 });
        assert_eq!(join("run(() -> {\n    foo(1);\n}, b);", 0).text, "run(() -> foo(1), b);");
        assert_eq!(join("run(() -> {\n    int y = 1;\n});", 0).text, "run(() -> { int y = 1;\n});");
        assert_eq!(
            join("    if (a) {\n        if (b) {\n            foo();\n        }\n    }\n", 4),
            Edited { text: "    if (a && b) {\n        foo();\n    }\n".into(), selection: 11..11 }
        );
        assert_eq!(join("if (a) {\n    if (b) foo();\n}", 0).text, "if (a && b) foo();");
        assert_eq!(join("if (a || c) {\n    if (b) foo();\n}", 0).text, "if ((a || c) && b) foo();");
        assert_eq!(join("if (a)\n    if (x == 1) foo();", 0).text, "if (a && x == 1) foo();");
        assert_eq!(join("} else if (a) {\n    if (b) foo();\n}", 0).text, "} else if (a && b) foo();");
        assert_eq!(join("if (a) {\n    if (b) foo();\n} else {\n}", 0).text, "if (a) { if (b) foo();\n} else {\n}");
        assert_eq!(join("if (a) {\n    if (b) foo();\n    bar();\n}", 0).text, "if (a) { if (b) foo();\n    bar();\n}");
        assert_eq!(join("if (a) {\n    if (b) {\n        foo();\n    } else {\n    }\n}", 0).text, "if (a) { if (b) {\n        foo();\n    } else {\n    }\n}");
        assert_eq!(kt("if (a) {\n    if (b) {\n        foo()\n    }\n}", 0).text, "if (a && b) {\n    foo()\n}");
        assert_eq!(kt("if (a) {\n    if (b) foo()\n}\nelse bar()", 0).text, "if (a) { if (b) foo()\n}\nelse bar()");
        assert_eq!(kt("    val x = foo()\n    if (x == null) return\n    bar(x)", 4), Edited { text: "    val x = foo() ?: return\n    bar(x)".into(), selection: 12..12 });
        assert_eq!(kt("val x: Int? = foo()\nif (null == x) {\n    throw E()\n}", 0).text, "val x: Int = foo() ?: throw E()");
        assert_eq!(kt("var x: Int? = foo()\nif (x == null) { return@f }", 0).text, "var x: Int? = foo() ?: return@f");
        assert_eq!(kt("val s = a + b\nif (s !is String) continue", 0).text, "val s = (a + b) as? String ?: continue");
        assert_eq!(kt("val x = a ?: return\nif (x == null) return", 0).text, "val x = a ?: return");
        // Not a jump, the variable used in it, an `else`, a `var` with no type: no elvis.
        assert_eq!(kt("fun f() {\n    val x = foo()\n    if (x == null) bar()\n}", 10).text, "fun f() {\n    val x = foo(); if (x == null) bar()\n}");
        assert_eq!(kt("val x = foo()\nif (x == null) throw E(x)", 0).text, "val x = foo(); if (x == null) throw E(x)");
        assert_eq!(kt("val x = foo()\nif (x == null) {\n    return\n}\nelse bar()", 0).text, "val x = foo(); if (x == null) {\n    return\n}\nelse bar()");
        assert_eq!(kt("var x = foo()\nif (x == null) return", 0).text, "var x = foo(); if (x == null) return");
        assert_eq!(kt("val y = foo()\nif (x == null) return", 0).text, "val y = foo(); if (x == null) return");
        let w = "fun f(x: Int) = when (x) {\n    1 -> foo()\n    2 -> foo()\n    3 -> bar()\n    else -> bar()\n}";
        assert_eq!(kt(w, 27), Edited { text: "fun f(x: Int) = when (x) {\n    1, 2 -> foo()\n    3 -> bar()\n    else -> bar()\n}".into(), selection: 31..31 });
        assert_eq!(kt(w, 42).text, "fun f(x: Int) = when (x) {\n    1 -> foo()\n    2 -> foo(); 3 -> bar()\n    else -> bar()\n}");
        assert_eq!(kt(w, 57).text, "fun f(x: Int) = when (x) {\n    1 -> foo()\n    2 -> foo()\n    3 -> bar(); else -> bar()\n}");
        assert_eq!(kt("when {\n    x > 0 -> \"a\"\n    x < 0 -> \"a\"\n}", 7).text, "when {\n    x > 0 || x < 0 -> \"a\"\n}");
        assert_eq!(kt("when (x) {\n    1 -> foo() // one\n    2 -> foo()\n}", 11).text, "when (x) {\n    1 -> foo() /* one */ 2 -> foo()\n}");
        assert_eq!(kt("val y = foo(a, b,\n)", 0), Edited { text: "val y = foo(a, b)".into(), selection: 16..16 });
        assert_eq!(kt("val y = listOf(\n    a,\n)", 16).text, "val y = listOf(\n    a,)");
        // Without the language: plain joins.
        assert_eq!(join_lines("// a\n// b", 0..0).unwrap().text, "// a // b");
    }

    #[test]
    fn line_ends_of_a_selection() {
        let text = "ab\ncd\nef";
        assert_eq!(line_ends_in(text, 1..7), vec![2, 5, 8]);
        // Ending at a line's start leaves that line out.
        assert_eq!(line_ends_in(text, 0..6), vec![2, 5]);
        assert_eq!(line_ends_in(text, 3..3), vec![5]);
        assert_eq!(line_ends_in("ab\n", 0..3), vec![2]);
    }

    #[test]
    fn deletes_lines_at_every_caret() {
        fn plain(t: &str) -> impl Fn(usize, usize) -> Range<usize> + '_ {
            move |a, b| line_start(t, a)..line_end(t, b)
        }
        // EditorDeleteLine: carets keep their columns on the line below.
        let text = "some text\nblah\nanother text\nanother line\nyet another line\nblah";
        let at = |line: usize, col: usize| text.split_inclusive('\n').take(line).map(str::len).sum::<usize>() + col;
        let carets = [(at(0, 0)..at(0, 5), at(0, 5)), (at(2, 12)..at(2, 12), at(2, 12)), (at(3, 4)..at(3, 4), at(3, 4)), (at(3, 6)..at(3, 6), at(3, 6))];
        let (out, carets) = delete_lines(text, &carets, plain(text));
        assert_eq!(out, "blah\nyet another line\nblah");
        let line2 = out.find("yet").unwrap();
        assert_eq!(carets, vec![4, line2 + 12, line2 + 4, line2 + 6]);
        // The last line takes the line break before it; the caret goes up.
        let text = "ab\ncdef";
        assert_eq!(delete_lines(text, &[(5..5, 5)], plain(text)), ("ab".to_owned(), vec![2]));
        // A selection ending at a line's start leaves that line.
        let text = "a\nb\nc\n";
        assert_eq!(delete_lines(text, &[(2..4, 4)], plain(text)).0, "a\nc\n");
        assert_eq!(delete_lines(text, &[(2..5, 5)], plain(text)).0, "a\n");
    }

    #[test]
    fn toggles_case() {
        let toggle = |text: &str, sel: Range<usize>| toggle_case(text, sel.clone(), toggle_to_lower(text, [toggle_case_range(text, sel)]), &[]);
        // The word at the caret, left selected.
        assert_eq!(toggle("val name = 1", 5..5), Edited { text: "val NAME = 1".into(), selection: 4..8 });
        assert_eq!(toggle("ABC", 0..3), Edited { text: "abc".into(), selection: 0..3 });
        // Any upper-case letter: lower case (IntelliJ's direction).
        assert_eq!(toggle("Hello", 0..5).text, "hello");
        assert_eq!(toggle("a1_b", 0..4).text, "A1_B");
        // EditorToggleCase: one direction for all the carets.
        let text = "some text\nSOME oThEr text";
        let sels = [0..0, 6..6, 7..7, 10..14, 15..22];
        let lower = toggle_to_lower(text, sels.iter().map(|s| toggle_case_range(text, s.clone())));
        assert!(lower);
        let (out, _) = each(text, &sels, false, |t, s| Some(toggle_case(t, s, lower, &[]))).unwrap();
        assert_eq!(out, "some text\nsome other text");
        let text = "some text\nsome other text";
        let lower = toggle_to_lower(text, sels.iter().map(|s| toggle_case_range(text, s.clone())));
        let (out, _) = each(text, &sels, false, |t, s| Some(toggle_case(t, s, lower, &[]))).unwrap();
        assert_eq!(out, "SOME TEXT\nSOME OTHER Text");
        // Escapes in a string keep their case.
        let text = r#"val s = "tab\there \u00e9\N" + \n"#;
        let string = text.find('"').unwrap()..text.rfind('"').unwrap() + 1;
        let all = 0..text.len();
        assert_eq!(toggle_case(text, all.clone(), false, &[string.clone()]).text, r#"VAL S = "TAB\tHERE \u00e9\N" + \N"#);
        assert_eq!(toggle_case(text, all, true, &[string]).text, r#"val s = "tab\there \u00e9\N" + \n"#);
    }

    #[test]
    fn declaration_lines_take_one_blank_line() {
        let text = "class A {\n    fun a() = 1\n\n    fun b() = 2\n\n    fun c() = 3\n}\n";
        let at = |s: &str| text.find(s).unwrap()..text.find(s).unwrap() + s.len();
        assert_eq!(&text[declaration_lines(text, at("fun a() = 1"))], "    fun a() = 1\n\n");
        assert_eq!(&text[declaration_lines(text, at("fun b() = 2"))], "    fun b() = 2\n\n");
        assert_eq!(&text[declaration_lines(text, at("fun c() = 3"))], "\n    fun c() = 3\n");
    }

    #[test]
    fn kotlin_joins_after_intellij() {
        let kotlin = JoinSyntax { line_comment: Some("//"), stars: true, java: false, forced_braces: [false; 3], kotlin: true };
        let join = |text: &str, at: &str| {
            let at = text.find(at).unwrap();
            join_lines_in(text, at..at, kotlin).unwrap().text
        };
        // Two statements in the block keep its braces.
        assert_eq!(join("fun f() {\n    if (a) {\n        b(); c()\n    }\n}\n", "if"), "fun f() {\n    if (a) { b(); c()\n    }\n}\n");
        // Blocks of `while`, `do`, `else` and an `if` with an `else` lose them.
        assert_eq!(join("fun f() {\n    while (true) {\n        if (b()) break\n    }\n}\n", "while"), "fun f() {\n    while (true) if (b()) break\n}\n");
        assert_eq!(join("fun f() {\n    do {\n        g()\n    } while (x)\n}\n", "do"), "fun f() {\n    do g() while (x)\n}\n");
        assert_eq!(join("fun f() {\n    if (a) b() else {\n        c()\n    }\n}\n", "if"), "fun f() {\n    if (a) b() else c()\n}\n");
        assert_eq!(join("fun f() {\n    if (a) {\n        b()\n    } else {\n        c()\n    }\n}\n", "if"), "fun f() {\n    if (a) b() else {\n        c()\n    }\n}\n");
        // A list on one line loses its trailing comma.
        assert_eq!(join("fun a(\n    a: Int,) {}\n", "a("), "fun a(a: Int) {}\n");
        assert_eq!(join("val x = b<Int,\n    >()\n", "b<"), "val x = b<Int>()\n");
        assert_eq!(join("val f = { a: Int,\n    b: Int, -> }\n", "{"), "val f = { a: Int, b: Int -> }\n");
        assert_eq!(join("when (x) {\n    1, 2,\n    3,\n    -> y\n}\n", "3,"), "when (x) {\n    1, 2,\n    3, -> y\n}\n");
        // Declaration and assignment: annotations, `;`, backticks.
        assert_eq!(join("fun f() {\n    @Volatile var v: Int; ;\n    `v` = 1\n}\n", "@"), "fun f() {\n    @Volatile var v: Int = 1\n}\n");
        // A `;` after a block in a body, and between a property's parts.
        assert_eq!(join("fun f() {\n    while (true) {\n        g()\n    }\n    h()\n}\n", "    }\n    h"), "fun f() {\n    while (true) {\n        g()\n    }; h()\n}\n");
        assert_eq!(join("class A {\n    var x: Int = 1\n        get() = 42\n}\n", "var"), "class A {\n    var x: Int = 1; get() = 42\n}\n");
        assert_eq!(join("class A {\n    val x: Int\n        get() = 42\n}\n", "val"), "class A {\n    val x: Int get() = 42\n}\n");
        assert_eq!(join("class A {\n    var x: Int\n        get() = 0\n        set(v) {}\n}\n", "get"), "class A {\n    var x: Int\n        get() = 0; set(v) {}\n}\n");
    }

    #[test]
    fn java_joins_after_intellij() {
        // After IntelliJ's codeInsight/joinLines test data.
        let java = JoinSyntax { line_comment: Some("//"), stars: true, java: true, forced_braces: [false; 3], kotlin: false };
        let join = |text: &str, sel: Range<usize>| join_lines_in(text, sel, java).unwrap();
        // A blank line goes, the next keeping its indent.
        assert_eq!(join("    foo();\n\n        bar();\n", 11..11), Edited { text: "    foo();\n        bar();\n".into(), selection: 19..19 });
        assert_eq!(join("\t}\n\t\n}", 3..3).text, "\t}\n}");
        // Switch labels.
        assert_eq!(join("  case 0:\n  case 1:\n", 2..2), Edited { text: "  case 0, 1:\n".into(), selection: 9..9 });
        assert_eq!(join("default:\ncase 0:\ncase 1:\ncase 2:\nx", 0..32).text, "default: case 0, 1, 2:\nx");
        // A `// …` that code follows becomes `/* … */`.
        assert_eq!(join("a(); //one\nb();\n", 0..0), Edited { text: "a(); /*one*/b();\n".into(), selection: 12..12 });
        assert_eq!(join("// one\nb();\n", 0..0).text, "/* one */b();\n");
        assert_eq!(join("a(); // one\n// two\n", 0..0).text, "a(); // one two\n");
        assert_eq!(join("a(); // one\nb(); // two\nc();\n", 0..27).text, "a(); /* one */b(); /* two */c();\n");
        // Not a `//` in a string or a block comment.
        assert_eq!(join("/*\n * http://a\n */\n", 5..5).text, "/*\n * http://a */\n");
        // Declarations of one type.
        assert_eq!(join("    int a;\n    int b;\n", 4..4).text, "    int a, b;\n");
        assert_eq!(join("final int a = 1;\nfinal int b = 2, c = 3;", 0..0), Edited { text: "final int a = 1, b = 2, c = 3;".into(), selection: 15..15 });
        assert_eq!(join("@X final int a = 1;\n@X final int /*+*/ b = 2;", 0..0).text, "@X final int a = 1, /*+*/ b = 2;");
        assert_eq!(join("int a;\nlong b;", 0..0).text, "int a; long b;");
        assert_eq!(join("var a = 1;\nvar b = 2;", 0..0).text, "var a = 1; var b = 2;");
        assert_eq!(join("String a;\nprivate String b;", 0..0).text, "String a; private String b;");
        // A literal initializer gives way to the value assigned after it.
        assert_eq!(join("int x = 0;\nx = 3;", 0..0).text, "int x = 3;");
        assert_eq!(join("String a = null;\na = \"sss\"; // why", 0..0).text, "String a = \"sss\"; // why");
        assert_eq!(join("int x = f();\nx = 3;", 0..0).text, "int x = f(); x = 3;");
        // Nested `if`s keep the outer one's spelling.
        assert_eq!(join("if(a) {\n    if(b) {\n        foo();\n    }\n}", 0..0).text, "if(a && b) {\n    foo();\n}");
    }
}
