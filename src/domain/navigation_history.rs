//! Navigation history, as IntelliJ's IdeDocumentHistory keeps it: Back /
//! Forward, recent files, and Recent Locations' visited and changed places.

/// A place in a file: (path, line, column).
pub type Position = (String, u32, u32);

/// Navigate › Back / Forward, as IntelliJ's `WorkspaceDocumentHistory`
/// keeps it.
#[derive(Default)]
pub struct NavHistory {
    back: Vec<Position>,
    forward: Vec<Position>,
}

/// `editor.navigation.history.stack.size`.
const STACK_LIMIT: usize = 150;

/// Places IntelliJ merges into one: the same file, fewer than 4 lines
/// apart (`TextEditorState.canBeMergedWith`).
fn same_place(a: &Position, b: &Position) -> bool {
    a.0 == b.0 && a.1.abs_diff(b.1) < 4
}

impl NavHistory {
    /// Remembers `here` for Back, in place of the last entry when it is
    /// the same place.
    fn remember(&mut self, here: Position) {
        if self.back.last().is_some_and(|last| same_place(last, &here)) {
            self.back.pop();
        }
        self.back.push(here);
        if self.back.len() > STACK_LIMIT {
            self.back.remove(0);
        }
    }

    /// A move to another place: remembers where we were and forgets Forward.
    pub fn jumped_from(&mut self, here: Option<Position>) {
        if let Some(here) = here {
            self.remember(here);
            self.forward.clear();
        }
    }

    /// The place to go Back to, if any; `here` becomes the next Forward.
    pub fn back(&mut self, here: Option<Position>) -> Option<Position> {
        let target = self.back.pop()?;
        self.forward.extend(here);
        Some(target)
    }

    /// The place to go Forward to, if any; `here` goes back on the Back
    /// list. Entries where we already are get skipped.
    pub fn forward(&mut self, here: Option<Position>) -> Option<Position> {
        let mut target = self.forward.pop()?;
        while here.as_ref().is_some_and(|here| same_place(here, &target)) {
            let Some(next) = self.forward.pop() else { break };
            target = next;
        }
        if let Some(here) = here {
            self.remember(here);
        }
        Some(target)
    }
}

/// Paths used recently, newest first, without repeats.
#[derive(Default)]
pub struct RecentPaths {
    paths: Vec<String>,
    limit: Option<usize>,
}

impl RecentPaths {
    pub fn with_limit(limit: usize) -> Self {
        Self { paths: Vec::new(), limit: Some(limit) }
    }

    /// Moves `path` to the front.
    pub fn touch(&mut self, path: &str) {
        self.paths.retain(|p| p != path);
        self.paths.insert(0, path.to_owned());
        if let Some(limit) = self.limit {
            self.paths.truncate(limit);
        }
    }

    pub fn remove(&mut self, path: &str) {
        self.paths.retain(|p| p != path);
    }
}

impl std::ops::Deref for RecentPaths {
    type Target = [String];

    fn deref(&self) -> &[String] {
        &self.paths
    }
}

/// A place for Recent Locations (Ctrl+Shift+E): visited, or also changed.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Place {
    pub path: String,
    pub line: u32,
    pub col: u32,
    #[serde(default)]
    pub changed: bool,
}

/// Recent Locations' places, newest first: a place near one already listed
/// (a few lines apart in the same file) replaces it, as IntelliJ merges them.
#[derive(Default)]
pub struct RecentPlaces {
    places: Vec<Place>,
}

impl RecentPlaces {
    const LIMIT: usize = 50;
    const NEAR: u32 = 2;

    /// Places read back from a saved session, newest first.
    pub fn restore(mut places: Vec<Place>) -> Self {
        places.truncate(Self::LIMIT);
        Self { places }
    }

    pub fn visit(&mut self, (path, line, col): Position) {
        self.add(Place { path, line, col, changed: false });
    }

    /// A visit of `here`, if there is one.
    pub fn extend_visit(&mut self, here: Option<Position>) {
        if let Some(here) = here {
            self.visit(here);
        }
    }

    /// `path`'s text changed from `old` to `new`: its places move with
    /// their lines, as IntelliJ's markers move with the text (a line diff,
    /// so edits at several carets or of the whole text keep them right);
    /// places in removed lines go to where the removal was.
    pub fn follow(&mut self, path: &str, old: &str, new: &str) {
        if old == new || !self.places.iter().any(|p| p.path == path) {
            return;
        }
        let lines: Vec<u32> = self.places.iter().filter(|p| p.path == path).map(|p| p.line).collect();
        let moved = crate::domain::debugger::follow_lines(old, new, &lines);
        for (p, line) in self.places.iter_mut().filter(|p| p.path == path).zip(moved) {
            p.line = line;
        }
    }

    /// Recent Locations' Delete: the place at `line` of `path` is forgotten.
    pub fn remove(&mut self, path: &str, line: u32) {
        self.places.retain(|p| !(p.path == path && p.line == line));
    }

    pub fn change(&mut self, (path, line, col): Position) {
        self.add(Place { path, line, col, changed: true });
    }

    fn add(&mut self, mut place: Place) {
        self.places.retain(|p| {
            let near = p.path == place.path && p.line.abs_diff(place.line) <= Self::NEAR;
            place.changed |= near && p.changed;
            !near
        });
        self.places.insert(0, place);
        self.places.truncate(Self::LIMIT);
    }
}

impl std::ops::Deref for RecentPlaces {
    type Target = [Place];

    fn deref(&self) -> &[Place] {
        &self.places
    }
}

/// Recent Locations' code around a place: the line with one before and
/// one after, their common indent removed, and the first one's 0-based
/// number.
pub fn snippet(text: &str, line: u32) -> (u32, String) {
    let lines: Vec<&str> = text.lines().collect();
    let at = (line as usize).min(lines.len().saturating_sub(1));
    let (from, to) = (at.saturating_sub(1), (at + 2).min(lines.len()));
    let chunk = lines.get(from..to).unwrap_or_default();
    let indent = chunk.iter().filter(|l| !l.trim().is_empty()).map(|l| l.len() - l.trim_start().len()).min().unwrap_or(0);
    let lines: Vec<&str> = chunk.iter().map(|l| l.get(indent..).unwrap_or(l.trim_start())).collect();
    (from as u32, lines.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(path: &str, line: u32) -> Position {
        (path.to_owned(), line, 0)
    }

    #[test]
    fn removes_a_place() {
        let mut places = RecentPlaces::default();
        places.visit(at("a", 1));
        places.change(at("b", 9));
        places.remove("a", 1);
        assert_eq!(places.iter().map(|p| (p.path.as_str(), p.line, p.changed)).collect::<Vec<_>>(), [("b", 9, true)]);
    }

    #[test]
    fn back_and_forward() {
        let mut nav = NavHistory::default();
        assert_eq!(nav.back(Some(at("a", 1))), None);
        nav.jumped_from(Some(at("a", 1)));
        nav.jumped_from(Some(at("b", 2)));
        assert_eq!(nav.back(Some(at("c", 3))), Some(at("b", 2)));
        assert_eq!(nav.back(Some(at("b", 2))), Some(at("a", 1)));
        assert_eq!(nav.back(Some(at("a", 1))), None);
        assert_eq!(nav.forward(Some(at("a", 1))), Some(at("b", 2)));
        assert_eq!(nav.forward(Some(at("b", 2))), Some(at("c", 3)));
        assert_eq!(nav.forward(None), None);
        // A new jump forgets Forward.
        assert_eq!(nav.back(Some(at("c", 3))), Some(at("b", 2)));
        nav.jumped_from(Some(at("b", 2)));
        assert_eq!(nav.forward(Some(at("d", 4))), None);
    }

    #[test]
    fn near_places_merge_and_the_stack_is_limited() {
        let mut nav = NavHistory::default();
        nav.jumped_from(Some(at("a", 1)));
        nav.jumped_from(Some(at("a", 4)));
        nav.jumped_from(Some(at("a", 8)));
        assert_eq!(nav.back(None), Some(at("a", 8)));
        assert_eq!(nav.back(None), Some(at("a", 4)));
        assert_eq!(nav.back(None), None);
        for line in 0..200 {
            nav.jumped_from(Some(at("a", line * 10)));
        }
        assert_eq!(std::iter::from_fn(|| nav.back(None)).count(), 150);
    }

    #[test]
    fn forward_skips_where_we_are() {
        let mut nav = NavHistory::default();
        nav.jumped_from(Some(at("a", 1)));
        nav.jumped_from(Some(at("b", 1)));
        nav.back(Some(at("c", 1)));
        nav.back(Some(at("b", 1)));
        assert_eq!(nav.forward(Some(at("b", 2))), Some(at("c", 1)));
    }

    #[test]
    fn remember_skips_repeats() {
        let mut nav = NavHistory::default();
        nav.remember(at("a", 1));
        nav.remember(at("a", 1));
        nav.jumped_from(Some(at("a", 1)));
        assert_eq!(nav.back(None), Some(at("a", 1)));
        assert_eq!(nav.back(None), None);
    }

    #[test]
    fn recent_paths_move_to_front_and_cap() {
        let mut recent = RecentPaths::with_limit(3);
        for p in ["a", "b", "c", "a", "d"] {
            recent.touch(p);
        }
        assert_eq!(&*recent, ["d", "a", "c"]);
        let mut unlimited = RecentPaths::default();
        for i in 0..60 {
            unlimited.touch(&i.to_string());
        }
        assert_eq!(unlimited.len(), 60);
    }

    #[test]
    fn recent_places_merge_nearby() {
        let mut places = RecentPlaces::default();
        places.visit(at("a", 10));
        places.change(at("b", 3));
        places.visit(at("a", 11));
        places.visit(at("b", 4));
        places.visit(at("b", 20));
        let got: Vec<(&str, u32, bool)> = places.iter().map(|p| (p.path.as_str(), p.line, p.changed)).collect();
        assert_eq!(got, [("b", 20, false), ("b", 4, true), ("a", 11, false)]);
    }

    #[test]
    fn snippets_around_a_line() {
        let text = "fun f() {\n    val a = 1\n    val b = 2\n\n    g()\n}\n";
        assert_eq!(snippet(text, 2), (1, "val a = 1\nval b = 2\n".to_owned()));
        assert_eq!(snippet(text, 0), (0, "fun f() {\n    val a = 1".to_owned()));
        assert_eq!(snippet(text, 99), (4, "    g()\n}".to_owned()));
    }

    #[test]
    fn places_follow_lines_added_and_removed() {
        let mut places = RecentPlaces::default();
        places.visit(at("a", 10));
        places.visit(at("a", 2));
        places.visit(at("b", 10));
        let old: String = (0..20).map(|i| format!("line {i}\n")).collect();
        let lines = |p: &RecentPlaces| p.iter().map(|p| (p.path.clone(), p.line)).collect::<Vec<_>>();
        // Three lines added after line 5.
        let mut v: Vec<String> = old.lines().map(str::to_owned).collect();
        v.splice(6..6, ["x".to_owned(), "y".into(), "z".into()]);
        let added = v.join("\n") + "\n";
        places.follow("a", &old, &added);
        assert_eq!(lines(&places), [("b".into(), 10), ("a".into(), 2), ("a".into(), 13)]);
        // Removing lines 6..=14: the place inside goes to where they were.
        let mut w = v.clone();
        w.drain(6..15);
        let removed = w.join("\n") + "\n";
        places.follow("a", &added, &removed);
        assert_eq!(lines(&places), [("b".into(), 10), ("a".into(), 2), ("a".into(), 6)]);
        // Lines added at two places at once (two carets): above both, between
        // and below them each move by what is above them.
        let mut places = RecentPlaces::default();
        for line in [1, 5, 9] {
            places.visit(at("a", line));
        }
        let mut v: Vec<String> = old.lines().map(str::to_owned).collect();
        v.insert(7, "dup 6".into());
        v.insert(3, "dup 2".into());
        places.follow("a", &old, &(v.join("\n") + "\n"));
        assert_eq!(lines(&places), [("a".into(), 11), ("a".into(), 6), ("a".into(), 1)]);
    }
}
