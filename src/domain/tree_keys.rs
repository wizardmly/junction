//! What the arrow keys do in a tree shown as rows (Swing's `JTree` with
//! IntelliJ's `TreeUtil` actions).

/// A row: how deep it is, and whether it is open (None: a leaf).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TreeRow {
    pub depth: usize,
    pub open: Option<bool>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TreeMove {
    Select(usize),
    /// Opens the row, or closes it.
    Toggle(usize),
}

/// What `key` does with the row `at` selected; `page` rows are visible.
/// None when the key isn't the tree's or there is nothing to do.
pub fn tree_move(rows: &[TreeRow], at: Option<usize>, key: &str, page: usize) -> Option<TreeMove> {
    let last = rows.len().checked_sub(1)?;
    let at = at.map(|at| at.min(last));
    let page = page.max(2) - 1;
    let to = match (key, at) {
        ("home", _) => 0,
        ("end", _) => last,
        ("up" | "down" | "pageup" | "pagedown", None) => 0,
        ("down", Some(at)) => (at + 1).min(last),
        ("up", Some(at)) => at.saturating_sub(1),
        ("pagedown", Some(at)) => (at + page).min(last),
        ("pageup", Some(at)) => at.saturating_sub(page),
        // Opens a node, then goes to its first child.
        ("right", Some(at)) => match rows[at].open? {
            false => return Some(TreeMove::Toggle(at)),
            true => (at + 1 <= last && rows[at + 1].depth > rows[at].depth).then_some(at + 1)?,
        },
        // Closes it, then goes to its parent.
        ("left", Some(at)) if rows[at].open == Some(true) => return Some(TreeMove::Toggle(at)),
        ("left", Some(at)) => rows[..at].iter().rposition(|r| r.depth < rows[at].depth)?,
        _ => return None,
    };
    Some(TreeMove::Select(to))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arrows_walk_the_tree() {
        let row = |depth, open| TreeRow { depth, open };
        // a > (b > c, d (closed)), e
        let rows = [row(0, Some(true)), row(1, Some(true)), row(2, None), row(1, Some(false)), row(0, None)];
        let press = |at, key| tree_move(&rows, at, key, 3);
        use TreeMove::*;
        assert_eq!(press(None, "down"), Some(Select(0)));
        assert_eq!(press(Some(0), "down"), Some(Select(1)));
        assert_eq!(press(Some(4), "down"), Some(Select(4)));
        assert_eq!(press(Some(9), "up"), Some(Select(3)), "the rows went away");
        assert_eq!(press(Some(0), "right"), Some(Select(1)));
        assert_eq!(press(Some(3), "right"), Some(Toggle(3)));
        assert_eq!(press(Some(2), "right"), None);
        assert_eq!(press(Some(2), "left"), Some(Select(1)));
        assert_eq!(press(Some(1), "left"), Some(Toggle(1)));
        assert_eq!(press(Some(3), "left"), Some(Select(0)));
        assert_eq!(press(Some(4), "left"), None);
        assert_eq!((press(Some(0), "pagedown"), press(Some(4), "home"), press(Some(0), "end")), (Some(Select(2)), Some(Select(0)), Some(Select(4))));
        assert_eq!(press(Some(0), "x"), None);
        assert_eq!(tree_move(&[], None, "down", 3), None);
    }
}
