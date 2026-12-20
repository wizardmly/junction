//! Junction: custom folding regions, as IntelliJ's `CustomFoldingBuilder`
//! finds them. A comment that opens a region (`//region Name`, or NetBeans'
//! `//<editor-fold desc="Name">`) folds down to the comment that closes it
//! (`//endregion`, `//</editor-fold>`), and collapses into the region's name.
//!
//! Like IntelliJ, the first marker comment in the file decides which of the
//! two styles the file uses (`getDefaultProvider`); the other style's
//! comments are plain comments there. The text is scanned line by line: a
//! marker is a line that is only a comment.
use ropey::Rope;

use super::folding::FoldRange;
use crate::input::RopeExt as _;

/// IntelliJ's two `CustomFoldingProvider`s.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Provider {
    /// `NetBeansCustomFoldingProvider`: `<editor-fold desc="?">` … `</editor-fold>`.
    NetBeans,
    /// `VisualStudioCustomFoldingProvider`: `region ?` … `endregion`.
    VisualStudio,
}

impl Provider {
    const ALL: [Provider; 2] = [Provider::NetBeans, Provider::VisualStudio];

    fn is_start(self, comment: &str) -> bool {
        match self {
            Provider::NetBeans => comment.contains("<editor-fold"),
            Provider::VisualStudio => after_marker(comment, "region").is_some(),
        }
    }

    fn is_end(self, comment: &str) -> bool {
        match self {
            Provider::NetBeans => comment.contains("</editor-fold"),
            Provider::VisualStudio => after_marker(comment, "endregion").is_some(),
        }
    }

    /// `getPlaceholderText`: the region's name, else `...`.
    fn placeholder(self, comment: &str) -> String {
        let text = match self {
            // `.*desc\s*=\s*"([^"]*)".*` replaced by the name; a comment
            // without one stays whole.
            Provider::NetBeans => desc(comment).unwrap_or(comment).trim(),
            Provider::VisualStudio => {
                let rest = after_marker(comment, "region").unwrap_or_default();
                if comment.starts_with("/*") { rest.strip_suffix("*/").unwrap_or(rest).trim() } else { rest.trim() }
            }
        };
        if text.is_empty() { "...".into() } else { text.into() }
    }
}

/// `[/*#-]*\s*<word>(.*)`: what follows `word` when the comment starts with it.
fn after_marker<'a>(comment: &'a str, word: &str) -> Option<&'a str> {
    comment.trim_start_matches(['/', '*', '#', '-']).trim_start().strip_prefix(word)
}

/// The `desc="…"` of an `<editor-fold>` comment (the last one, as the greedy
/// `.*` before it finds).
fn desc(comment: &str) -> Option<&str> {
    let mut found = None;
    for (at, _) in comment.match_indices("desc") {
        let rest = comment[at + 4..].trim_start();
        let Some(rest) = rest.strip_prefix('=') else { continue };
        let Some(rest) = rest.trim_start().strip_prefix('"') else { continue };
        if let Some(end) = rest.find('"') {
            found = Some(&rest[..end]);
        }
    }
    found
}

/// The comment a line holds when the line is only a comment: `// …` or a
/// one-line `/* … */`, trimmed.
fn line_comment(line: &str) -> Option<&str> {
    let line = line.trim();
    (line.starts_with("//") || (line.len() >= 4 && line.starts_with("/*") && line.ends_with("*/"))).then_some(line)
}

/// The provider of the first marker comment, as `getDefaultProvider` picks it.
fn provider_of(comment: &str) -> Option<Provider> {
    Provider::ALL.into_iter().find(|p| p.is_start(comment) || p.is_end(comment))
}

/// The custom regions of `text`, by start line. Unclosed and unopened markers
/// fold nothing; regions nest.
pub(crate) fn custom_regions(text: &Rope) -> Vec<FoldRange> {
    let mut provider = None;
    let mut open = Vec::new();
    let mut regions = Vec::new();
    for (row, line) in text.iter_lines().enumerate() {
        // Cheap test first: only lines whose first non-blank is `/`.
        if line.chars().find(|c| !c.is_whitespace()) != Some('/') {
            continue;
        }
        let line = line.to_string();
        let Some(comment) = line_comment(&line) else { continue };
        let Some(p) = provider.or_else(|| provider_of(comment)) else { continue };
        provider = Some(p);
        if p.is_start(comment) {
            open.push(row);
        } else if p.is_end(comment)
            && let Some(start) = open.pop()
        {
            regions.push(FoldRange::new(start, row));
        }
    }
    regions.sort_by_key(|r| r.start_line);
    regions
}

/// Junction: the custom regions of `text` with their placeholders, by start
/// line, for Navigate › Custom Folding (`GotoCustomRegionAction`).
pub fn custom_regions_with_names(text: &Rope) -> Vec<(FoldRange, String)> {
    custom_regions(text)
        .into_iter()
        .map(|r| {
            let name = region_placeholder(&text.slice_line(r.start_line).to_string(), &text.slice_line(r.end_line).to_string());
            (r, name.unwrap_or_else(|| "...".into()))
        })
        .collect()
}

/// Junction: the start lines of the custom regions of `text` that a newly
/// opened file shows folded, as IntelliJ's `isCollapsedByDefault`: every
/// region when `all` (Code Folding › Fold by default › Custom folding
/// regions, `COLLAPSE_CUSTOM_FOLDING_REGIONS`), else the `<editor-fold>`
/// ones whose start says `defaultstate="collapsed"`
/// (`NetBeansCustomFoldingProvider`).
pub fn custom_regions_folded_by_default(text: &str, all: bool) -> Vec<usize> {
    if !text.contains("region") && !text.contains("editor-fold") {
        return Vec::new();
    }
    let rope = Rope::from(text);
    custom_regions(&rope)
        .into_iter()
        .filter(|r| all || line_comment(&rope.slice_line(r.start_line).to_string()).is_some_and(collapsed_state))
        .map(|r| r.start_line)
        .collect()
}

/// `.*defaultstate\s*=\s*"collapsed".*`
fn collapsed_state(comment: &str) -> bool {
    comment.match_indices("defaultstate").any(|(at, _)| {
        comment[at + "defaultstate".len()..].trim_start().strip_prefix('=').is_some_and(|rest| rest.trim_start().starts_with("\"collapsed\""))
    })
}

/// Whether `line` opens a custom region of either style, for telling a custom
/// region's candidate from the syntax tree's.
pub(crate) fn is_region_start(line: &str) -> bool {
    line_comment(line).is_some_and(|c| Provider::ALL.into_iter().any(|p| p.is_start(c)))
}

/// Whether any of `rows` of `text` could be a marker, so an edit there may
/// change the regions.
pub(crate) fn mentions_marker(text: &Rope, rows: std::ops::RangeInclusive<usize>) -> bool {
    let last = text.lines_len().saturating_sub(1);
    (*rows.start()..=(*rows.end()).min(last)).any(|row| {
        let line = text.slice_line(row).to_string();
        line.contains("region") || line.contains("editor-fold")
    })
}

/// The placeholder of a region from `first` (its opening comment line) to
/// `last` (its closing one), or `None` when they are not such a pair.
pub(crate) fn region_placeholder(first: &str, last: &str) -> Option<String> {
    let (start, end) = (line_comment(first)?, line_comment(last)?);
    let provider = Provider::ALL.into_iter().find(|p| p.is_start(start) && p.is_end(end))?;
    Some(provider.placeholder(start))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn regions(text: &str) -> Vec<(usize, usize)> {
        custom_regions(&Rope::from(text)).into_iter().map(|r| (r.start_line, r.end_line)).collect()
    }

    #[test]
    fn region_comments_fold_to_their_end_and_nest() {
        let text = "class A {\n    //region Outer\n    fun a() {}\n    // region Inner\n    fun b() {}\n    // endregion\n    //endregion\n}\n";
        assert_eq!(regions(text), vec![(1, 6), (3, 5)]);
    }

    #[test]
    fn editor_fold_comments_fold_too() {
        let text = "//<editor-fold desc=\"Getters\">\nfun a() = 1\n//</editor-fold>\n";
        assert_eq!(regions(text), vec![(0, 2)]);
    }

    #[test]
    fn the_first_marker_decides_the_style() {
        let text = "//region A\n//<editor-fold desc=\"B\">\nx\n//</editor-fold>\n//endregion\n";
        assert_eq!(regions(text), vec![(0, 4)]);
    }

    #[test]
    fn unmatched_markers_and_code_fold_nothing() {
        assert_eq!(regions("//endregion\n//region A\nval region = 1\n"), vec![]);
        assert_eq!(regions("val a = 1 //region\nval b = 2 //endregion\n"), vec![]);
    }

    #[test]
    fn editor_folds_marked_collapsed_start_folded() {
        let text = "class A {\n    //<editor-fold defaultstate=\"collapsed\" desc=\"Fields\">\n    val a = 1\n    //</editor-fold>\n    //<editor-fold desc=\"Getters\">\n    fun a() = a\n    //</editor-fold>\n}\n";
        assert_eq!(custom_regions_folded_by_default(text, false), vec![1]);
        assert_eq!(custom_regions_folded_by_default(text, true), vec![1, 4]);
        // Spaces around `=` are fine; another state or a region comment is not.
        assert_eq!(custom_regions_folded_by_default("//<editor-fold defaultstate = \"collapsed\">\nx\n//</editor-fold>\n", false), vec![0]);
        assert_eq!(custom_regions_folded_by_default("//<editor-fold defaultstate=\"expanded\">\nx\n//</editor-fold>\n", false), Vec::<usize>::new());
        assert_eq!(custom_regions_folded_by_default("//region A\nx\n//endregion\n", false), Vec::<usize>::new());
        assert_eq!(custom_regions_folded_by_default("//region A\nx\n//endregion\n", true), vec![0]);
    }

    #[test]
    fn placeholders_are_the_region_names() {
        assert_eq!(region_placeholder("    //region Getters", "    //endregion").as_deref(), Some("Getters"));
        assert_eq!(region_placeholder("// region", "// endregion").as_deref(), Some("..."));
        assert_eq!(region_placeholder("/* region Names */", "/* endregion */").as_deref(), Some("Names"));
        assert_eq!(
            region_placeholder("//<editor-fold defaultstate=\"collapsed\" desc=\"Fields\">", "//</editor-fold>").as_deref(),
            Some("Fields")
        );
        // No name: the comment itself, as IntelliJ's replaceFirst leaves it.
        assert_eq!(region_placeholder("//<editor-fold>", "//</editor-fold>").as_deref(), Some("//<editor-fold>"));
        assert_eq!(region_placeholder("//region A", "//</editor-fold>"), None);
        assert_eq!(region_placeholder("fun a() {", "}"), None);
    }
}
