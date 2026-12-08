//! Quick Documentation without a language server, as IntelliJ shows it: the
//! whole declaration (its annotations, and a signature that spans several
//! lines up to the body), then its KDoc / Javadoc as text, with the
//! `@param`, `@return`, `@throws` and `@see` tags under IntelliJ's headings
//! (`Params:`, `Returns:`, `Throws:`, `See Also:`).

/// The most lines a signature shows.
const MAX_LINES: usize = 30;

/// The declaration whose name is on the 0-based `line`: its annotations and
/// its signature up to the body (`{`, a Kotlin `=`, a Java `;`), dedented.
pub fn declaration(source: &str, line: u32) -> Option<String> {
    let lines: Vec<&str> = source.lines().collect();
    let line = line as usize;
    lines.get(line)?;
    let first = annotations_start(&lines, line);
    let mut out: Vec<String> = lines[first..line].iter().map(|l| l.to_string()).collect();
    let mut depth = 0i32;
    let mut i = line;
    'lines: while i < lines.len() && out.len() < MAX_LINES {
        let text = lines[i];
        let chars: Vec<(usize, char)> = text.char_indices().collect();
        let mut k = 0;
        let mut quote: Option<char> = None;
        while k < chars.len() {
            let (at, c) = chars[k];
            let next = chars.get(k + 1).map(|&(_, c)| c);
            if let Some(q) = quote {
                if c == '\\' {
                    k += 1;
                } else if c == q {
                    quote = None;
                }
                k += 1;
                continue;
            }
            match c {
                '"' | '\'' => quote = Some(c),
                '/' if next == Some('/') => break,
                '(' | '[' => depth += 1,
                ')' | ']' => depth -= 1,
                '{' if depth > 0 => depth += 1,
                '}' if depth > 0 => depth -= 1,
                '{' | ';' if depth <= 0 => {
                    out.push(text[..at].to_owned());
                    break 'lines;
                }
                '=' if depth <= 0 => {
                    let prev = k.checked_sub(1).map(|p| chars[p].1);
                    let compound = matches!(prev, Some('=' | '!' | '<' | '>')) || matches!(next, Some('=' | '>'));
                    if !compound {
                        out.push(text[..at].to_owned());
                        break 'lines;
                    }
                }
                _ => {}
            }
            k += 1;
        }
        out.push(text.to_owned());
        i += 1;
        if depth <= 0 && !continues(text, lines.get(i..).unwrap_or_default()) {
            break;
        }
    }
    let out: Vec<String> = out.into_iter().map(|l| l.trim_end().to_owned()).collect();
    let indent = out.iter().filter(|l| !l.trim().is_empty()).map(|l| l.len() - l.trim_start().len()).min().unwrap_or(0);
    let text = out.iter().map(|l| l.get(indent..).unwrap_or(l.trim_start())).collect::<Vec<_>>().join("\n");
    let text = text.trim_end();
    (!text.trim().is_empty()).then(|| text.to_owned())
}

/// The signature goes on past a line that leaves nothing open: a
/// supertype list or a return type on the next line, a `where` clause.
fn continues(line: &str, rest: &[&str]) -> bool {
    let line = line.trim_end();
    if line.ends_with(',') || line.ends_with(':') || line.ends_with("->") {
        return true;
    }
    let Some(next) = rest.iter().map(|l| l.trim()).find(|l| !l.is_empty()) else { return false };
    [":", "where ", "throws ", "extends ", "implements ", ",", "->"].iter().any(|p| next.starts_with(p))
}

/// The first line of the annotations right above `line`.
fn annotations_start(lines: &[&str], line: usize) -> usize {
    let mut first = line;
    while first > 0 && lines[first - 1].trim_start().starts_with('@') {
        first -= 1;
    }
    first
}

/// The KDoc or Javadoc comment right above the declaration on `line` (its
/// annotations between them), as Markdown.
pub fn doc_comment(source: &str, line: u32) -> Option<String> {
    let lines: Vec<&str> = source.lines().collect();
    let line = line as usize;
    lines.get(line)?;
    let end = annotations_start(&lines, line).checked_sub(1)?;
    if !lines[end].trim_end().ends_with("*/") {
        return None;
    }
    let start = (0..=end).rev().find(|&i| lines[i].trim_start().starts_with("/*"))?;
    if !lines[start].trim_start().starts_with("/**") {
        return None;
    }
    let body: Vec<String> = lines[start..=end]
        .iter()
        .enumerate()
        .map(|(n, l)| {
            let mut l = l.trim();
            if n == 0 {
                l = l.trim_start_matches("/**");
            }
            if n == end - start {
                l = l.strip_suffix("*/").unwrap_or(l);
            }
            let l = l.trim_start();
            let l = l.strip_prefix('*').map_or(l, |rest| rest.strip_prefix(' ').unwrap_or(rest));
            l.trim_end().to_owned()
        })
        .collect();
    render(&body)
}

/// The comment's lines as Markdown: the description, then the tags.
fn render(body: &[String]) -> Option<String> {
    let mut description: Vec<String> = Vec::new();
    // (heading, entries) in the order they first appear.
    let mut sections: Vec<(&'static str, Vec<String>)> = Vec::new();
    let mut in_tag = false;
    for line in body {
        let trimmed = line.trim();
        if let Some(tag) = trimmed.strip_prefix('@') {
            let (name, rest) = tag.split_once(char::is_whitespace).unwrap_or((tag, ""));
            let rest = rest.trim();
            let (heading, entry) = match name {
                "param" | "property" => {
                    let (what, desc) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
                    (if name == "param" { "Params" } else { "Properties" }, named(what, desc))
                }
                "throws" | "exception" => {
                    let (what, desc) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
                    ("Throws", named(what, desc))
                }
                "return" | "returns" => ("Returns", rest.to_owned()),
                "see" => ("See Also", format!("`{}`", rest.replace('#', "."))),
                "receiver" => ("Receiver", rest.to_owned()),
                "since" => ("Since", rest.to_owned()),
                "author" => ("Author", rest.to_owned()),
                "sample" => ("Samples", format!("`{rest}`")),
                "constructor" => ("Constructor", rest.to_owned()),
                // Others (`@suppress`, `@hide`…) aren't shown.
                _ => {
                    in_tag = false;
                    continue;
                }
            };
            match sections.iter_mut().find(|(h, _)| *h == heading) {
                Some((_, entries)) => entries.push(entry),
                None => sections.push((heading, vec![entry])),
            }
            in_tag = true;
        } else if in_tag {
            if !trimmed.is_empty() {
                if let Some(last) = sections.last_mut().and_then(|(_, e)| e.last_mut()) {
                    last.push(' ');
                    last.push_str(trimmed);
                }
            }
        } else {
            description.push(line.clone());
        }
    }
    let mut out = inline(&description.join("\n")).trim().to_owned();
    while out.contains("\n\n\n") {
        out = out.replace("\n\n\n", "\n\n");
    }
    for (heading, entries) in sections {
        if !out.is_empty() {
            out.push_str("\n\n");
        }
        out.push_str(&format!("**{heading}:**"));
        for entry in entries {
            out.push_str(&format!("\n- {}", inline(&entry)));
        }
    }
    (!out.is_empty()).then_some(out)
}

fn named(what: &str, desc: &str) -> String {
    // `@param name - text`: the dash is IntelliJ's own.
    let desc = desc.trim();
    let desc = desc.strip_prefix(['-', '–']).map_or(desc, str::trim_start);
    if desc.is_empty() { format!("`{what}`") } else { format!("`{what}` – {desc}") }
}

/// Javadoc's inline tags and paragraphs, KDoc's `[links]`, as Markdown.
fn inline(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(['{', '[', '<']) {
        out.push_str(&rest[..at]);
        let tail = &rest[at..];
        if let Some(tag) = tail.strip_prefix("{@") {
            if let Some(end) = tag.find('}') {
                let inner = &tag[..end];
                let (name, arg) = inner.split_once(char::is_whitespace).unwrap_or((inner, ""));
                let arg = arg.trim();
                match name {
                    "code" | "literal" => out.push_str(&format!("`{arg}`")),
                    "link" | "linkplain" | "value" => {
                        // `{@link Type#member label}`: the label if given.
                        let (target, label) = arg.split_once(char::is_whitespace).unwrap_or((arg, ""));
                        let shown = if label.trim().is_empty() { target.trim_start_matches('#').replace('#', ".") } else { label.trim().to_owned() };
                        out.push_str(&format!("`{shown}`"));
                    }
                    _ => out.push_str(arg),
                }
                rest = &tag[end + 1..];
                continue;
            }
        }
        if let Some(link) = tail.strip_prefix('[') {
            // A KDoc link `[Type.member]`, not a Markdown `[text](url)`.
            if let Some(end) = link.find(']') {
                let target = &link[..end];
                let plain = !target.is_empty() && target.chars().all(|c| c.is_alphanumeric() || matches!(c, '.' | '_' | '#'));
                if plain && !link[end + 1..].starts_with('(') && !link[end + 1..].starts_with('[') {
                    out.push_str(&format!("`{target}`"));
                    rest = &link[end + 1..];
                    continue;
                }
            }
        }
        if let Some(end) = tail.find('>') {
            let tag = tail[1..end].trim().to_ascii_lowercase();
            let name = tag.trim_start_matches('/').split_whitespace().next().unwrap_or("");
            let html = matches!(name, "p" | "br" | "b" | "i" | "em" | "strong" | "code" | "ul" | "ol" | "li" | "pre" | "tt");
            if tail.starts_with('<') && html {
                match (name, tag.starts_with('/')) {
                    ("p", false) | ("ul" | "ol" | "pre", _) => out.push_str("\n\n"),
                    ("br", _) => out.push('\n'),
                    ("li", false) => out.push_str("\n- "),
                    ("b" | "strong", _) => out.push_str("**"),
                    ("i" | "em", _) => out.push('*'),
                    ("code" | "tt", _) => out.push('`'),
                    _ => {}
                }
                rest = &tail[end + 1..];
                continue;
            }
        }
        out.push_str(&tail[..1]);
        rest = &tail[1..];
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn multi_line_kotlin_function() {
        let src = "\
/**
 * Remembers the [NavigationState].
 *
 * @param startKey - the first screen
 * @param topLevelKeys the tabs,
 *   one per destination
 * @return the state
 */
@Composable
fun rememberNavigationState(
    startKey: NavKey,
    topLevelKeys: Set<NavKey> = emptySet(),
): NavigationState {
    return remember { NavigationState() }
}
";
        assert_eq!(
            declaration(src, 9).unwrap(),
            "@Composable\nfun rememberNavigationState(\n    startKey: NavKey,\n    topLevelKeys: Set<NavKey> = emptySet(),\n): NavigationState"
        );
        assert_eq!(
            doc_comment(src, 9).unwrap(),
            "Remembers the `NavigationState`.\n\n**Params:**\n- `startKey` – the first screen\n- `topLevelKeys` – the tabs, one per destination\n\n**Returns:**\n- the state"
        );
    }

    #[test]
    fn kotlin_ends() {
        let src = "    val isOffline: StateFlow<Boolean> = networkMonitor.isOnline\n";
        assert_eq!(declaration(src, 0).unwrap(), "val isOffline: StateFlow<Boolean>");
        let src = "fun Int.twice() = this * 2\n";
        assert_eq!(declaration(src, 0).unwrap(), "fun Int.twice()");
        let src = "class NiaAppState(\n    val navigationState: NavigationState,\n    coroutineScope: CoroutineScope,\n) {\n";
        assert_eq!(declaration(src, 0).unwrap(), "class NiaAppState(\n    val navigationState: NavigationState,\n    coroutineScope: CoroutineScope,\n)");
        let src = "class Repo @Inject constructor(\n    private val dao: Dao,\n) : UserDataRepository,\n    Other {\n";
        assert_eq!(declaration(src, 0).unwrap(), "class Repo @Inject constructor(\n    private val dao: Dao,\n) : UserDataRepository,\n    Other");
        let src = "data class Topic(val id: String)\n\nfun next() {}\n";
        assert_eq!(declaration(src, 0).unwrap(), "data class Topic(val id: String)");
        let src = "fun f(onClick: () -> Unit = { }, s: String = \"{\") = Unit\n";
        assert_eq!(declaration(src, 0).unwrap(), "fun f(onClick: () -> Unit = { }, s: String = \"{\")");
        assert!(doc_comment(src, 0).is_none());
    }

    #[test]
    fn java_method_and_javadoc() {
        let src = "\
    /**
     * Returns the {@code count} of {@link Foo#bar items}.<p>
     * See {@link java.util.List}.
     * @throws IOException when it fails
     */
    @Override
    @NonNull
    public int count(String a,
                     int b) throws IOException {
";
        assert_eq!(declaration(src, 7).unwrap(), "@Override\n@NonNull\npublic int count(String a,\n                 int b) throws IOException");
        assert_eq!(
            doc_comment(src, 7).unwrap(),
            "Returns the `count` of `items`.\n\nSee `java.util.List`.\n\n**Throws:**\n- `IOException` – when it fails"
        );
        let src = "    private final int x = 1;\n";
        assert_eq!(declaration(src, 0).unwrap(), "private final int x");
        let src = "/* not a doc */\nint y;\n";
        assert!(doc_comment(src, 1).is_none());
        assert_eq!(declaration(src, 1).unwrap(), "int y");
    }
}
