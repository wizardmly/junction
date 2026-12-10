//! Navigate › Navigate in File › Next / Previous Method, as IntelliJ's
//! MethodDownHandler / MethodUpHandler: the caret goes to the next (or
//! previous) stop on another line. Java stops as JavaMethodNavigationOffsetProvider
//! does, at methods, constructors, class names and the classes' closing
//! braces but not fields; other languages at every Structure element
//! (MethodUpDownUtil's default), Kotlin's properties included.

use super::lang::Lang;
use super::symbols;

/// The places the caret stops at, as 0-based (line, UTF-16 column), sorted.
pub fn stops(lang: Lang, text: &str) -> Vec<(u32, u32)> {
    let lines: Vec<&str> = text.lines().collect();
    let mut out = Vec::new();
    for s in symbols::extract(lang, text) {
        if lang == Lang::Java {
            if !s.kind.is_type() && !s.kind.is_callable() {
                continue;
            }
            if s.kind.is_type() {
                let line = lines.get(s.end_line as usize).copied().unwrap_or("");
                if let Some(at) = line.rfind('}') {
                    out.push((s.end_line, line[..at].encode_utf16().count() as u32));
                }
            }
        }
        out.push((s.line, s.col));
    }
    out.sort_unstable();
    out.dedup();
    out
}

/// The stop to go to from the caret's line: the first on a later line, or
/// the last on an earlier one.
pub fn target(stops: &[(u32, u32)], caret_line: u32, down: bool) -> Option<(u32, u32)> {
    if down {
        stops.iter().find(|(line, _)| *line > caret_line).copied()
    } else {
        stops.iter().rev().find(|(line, _)| *line < caret_line).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn java_stops_at_methods_classes_and_closing_braces() {
        let text = "class A {\n    int field;\n    A() {}\n    void run() {\n    }\n    static class B {\n        void go() {}\n    }\n}\n";
        assert_eq!(stops(Lang::Java, text), vec![(0, 6), (2, 4), (3, 9), (5, 17), (6, 13), (7, 4), (8, 0)]);
    }

    #[test]
    fn kotlin_stops_at_structure_elements() {
        let text = "class Repo(val dao: Dao) {\n    val count = 1\n\n    fun load() {\n    }\n}\n\nfun top() = 1\n";
        let found = stops(Lang::Kotlin, text);
        for stop in [(0, 6), (1, 8), (3, 8), (7, 4)] {
            assert!(found.contains(&stop), "{stop:?} in {found:?}");
        }
    }

    #[test]
    fn goes_to_other_lines_only() {
        let stops = [(0, 6), (3, 9), (3, 20), (7, 4)];
        assert_eq!(target(&stops, 3, true), Some((7, 4)));
        assert_eq!(target(&stops, 3, false), Some((0, 6)));
        assert_eq!(target(&stops, 2, true), Some((3, 9)));
        assert_eq!(target(&stops, 7, true), None);
        assert_eq!(target(&stops, 0, false), None);
    }
}
