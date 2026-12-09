//! Next / Previous Highlighted Error (F2 / Shift+F2): which problem the
//! caret goes to, as IntelliJ's `GotoNextErrorHandler` picks it.

use crate::domain::diagnostics::{Pos, Severity};

/// The index into `problems` (each one's start and severity) of the one
/// to go to from `caret`: the nearest start after the caret going forward,
/// before it going back, wrapping around at the file's end. With
/// `errors_first` (IntelliJ's default "Problems with Highest Priority")
/// warnings only count when there are no errors; otherwise every problem
/// does ("All Problems").
pub fn target(problems: &[(Pos, Severity)], caret: Pos, forward: bool, errors_first: bool) -> Option<usize> {
    let errors = errors_first && problems.iter().any(|(_, s)| *s == Severity::Error);
    let candidates = problems.iter().enumerate().filter(|(_, (_, s))| !errors || *s == Severity::Error).map(|(ix, (at, _))| (ix, *at));
    let pick = |best: Option<(usize, Pos)>, (ix, at): (usize, Pos)| -> Option<(usize, Pos)> {
        let better = match best {
            None => true,
            Some((_, old)) if forward => {
                // After the caret beats before it (the wrap); then the nearest.
                if (caret < old) != (caret < at) { caret < at } else { at < old }
            }
            Some((_, old)) => {
                if (at < caret) != (old < caret) { at < caret } else { at > old }
            }
        };
        if better { Some((ix, at)) } else { best }
    };
    candidates.fold(None, pick).map(|(ix, _)| ix)
}

#[cfg(test)]
mod tests {
    use super::*;
    use Severity::{Error, Warning};

    fn p(line: u32, col: u32) -> Pos {
        Pos::new(line, col)
    }

    #[test]
    fn goes_to_the_nearest_error_and_wraps() {
        let problems = [(p(2, 0), Error), (p(5, 4), Warning), (p(8, 1), Error)];
        assert_eq!(target(&problems, p(0, 0), true, true), Some(0));
        // At an error's start, F2 goes on to the next one.
        assert_eq!(target(&problems, p(2, 0), true, true), Some(2));
        assert_eq!(target(&problems, p(9, 0), true, true), Some(0));
        assert_eq!(target(&problems, p(8, 1), false, true), Some(0));
        assert_eq!(target(&problems, p(1, 0), false, true), Some(2));
    }

    #[test]
    fn warnings_only_without_errors() {
        let problems = [(p(2, 0), Warning), (p(5, 4), Warning)];
        assert_eq!(target(&problems, p(3, 0), true, true), Some(1));
        assert_eq!(target(&problems, p(3, 0), false, true), Some(0));
        assert_eq!(target(&[], p(3, 0), true, true), None);
    }

    #[test]
    fn all_problems_counts_warnings_too() {
        let problems = [(p(2, 0), Error), (p(5, 4), Warning), (p(8, 1), Error)];
        assert_eq!(target(&problems, p(3, 0), true, false), Some(1));
        assert_eq!(target(&problems, p(8, 0), false, false), Some(1));
        assert_eq!(target(&problems, p(3, 0), true, true), Some(2));
    }
}
