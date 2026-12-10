//! Code › Folding's recursive and level actions, as IntelliJ's
//! ExpandRegionRecursivelyAction / CollapseRegionRecursivelyAction
//! (BaseFoldingHandler.getFoldRegionsForCaret) and BaseExpandToLevelAction.
//! A region is its first and last line and whether it's folded; the
//! answer is which regions, by first line, to fold (true) or open.

/// A foldable region: first line, last line, folded.
pub type Region = (usize, usize, bool);

fn contains(outer: &Region, inner: &Region) -> bool {
    outer.0 <= inner.0 && inner.1 <= outer.1
}

/// The region starting on `line`, else the innermost one around it that
/// `wanted` accepts.
fn root_at(regions: &[Region], line: usize, wanted: impl Fn(&Region) -> bool) -> Option<Region> {
    let starting = regions.iter().filter(|r| r.0 == line).max_by_key(|r| r.1).copied();
    starting.filter(|r| wanted(r)).or_else(|| regions.iter().filter(|r| r.0 <= line && line <= r.1 && wanted(r)).min_by_key(|r| r.1 - r.0).copied())
}

/// Expand / Collapse Recursively: the region at the caret's line and every
/// region inside it. Collapse starts from an open one, Expand from any
/// starting on the line or else a folded one around it.
pub fn recursively(regions: &[Region], line: usize, collapse: bool) -> Vec<(usize, bool)> {
    let root = if collapse {
        root_at(regions, line, |r| !r.2)
    } else {
        regions.iter().filter(|r| r.0 == line).max_by_key(|r| r.1).copied().or_else(|| root_at(regions, line, |r| r.2))
    };
    let Some(root) = root else { return Vec::new() };
    regions.iter().filter(|r| contains(&root, r)).map(|r| (r.0, collapse)).collect()
}

/// Expand to Level N (at the caret's line) or Expand All to Level N
/// (`line` None): regions fewer than N levels below the root (or, for the
/// whole file, the top-level ones) open, those N below fold, deeper ones
/// stay as they are.
pub fn to_level(regions: &[Region], line: Option<usize>, level: usize) -> Vec<(usize, bool)> {
    let root = match line {
        Some(line) => match root_at(regions, line, |_| true) {
            Some(root) => Some(root),
            None => return Vec::new(),
        },
        None => None,
    };
    // Outer regions first, so a region's depth is the regions around it.
    let mut sorted: Vec<Region> = regions.to_vec();
    sorted.sort_by_key(|r| (r.0, std::cmp::Reverse(r.1)));
    let depth = |r: &Region| sorted.iter().filter(|o| *o != r && contains(o, r)).count();
    let root_depth = root.map_or(0, |r| depth(&r));
    sorted
        .iter()
        .filter(|r| root.is_none_or(|root| contains(&root, r)))
        .filter_map(|r| {
            match (depth(r) - root_depth).cmp(&level) {
                std::cmp::Ordering::Less => Some((r.0, false)),
                std::cmp::Ordering::Equal => Some((r.0, true)),
                std::cmp::Ordering::Greater => None,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    // class A {          0..20
    //   fun b() {        2..8
    //     if (x) {       3..5
    //     }
    //   }
    //   fun c() {        10..18
    //     when {         11..15
    //     }
    //   }
    // }
    const REGIONS: [Region; 5] = [(0, 20, false), (2, 8, false), (3, 5, true), (10, 18, true), (11, 15, false)];

    fn sorted(mut v: Vec<(usize, bool)>) -> Vec<(usize, bool)> {
        v.sort();
        v
    }

    #[test]
    fn recursive_from_the_line_or_around_it() {
        assert_eq!(sorted(recursively(&REGIONS, 2, true)), [(2, true), (3, true)]);
        assert_eq!(sorted(recursively(&REGIONS, 10, false)), [(10, false), (11, false)]);
        // Inside b's body: the innermost open one around for Collapse…
        assert_eq!(sorted(recursively(&REGIONS, 6, true)), [(2, true), (3, true)]);
        // …and the innermost folded one for Expand.
        assert_eq!(sorted(recursively(&REGIONS, 12, false)), [(10, false), (11, false)]);
        assert!(recursively(&REGIONS, 25, true).is_empty());
    }

    #[test]
    fn levels() {
        // Expand All to Level 1: the class open, its members folded.
        assert_eq!(sorted(to_level(&REGIONS, None, 1)), [(0, false), (2, true), (10, true)]);
        // Level 2: members open, what's in them folded.
        assert_eq!(sorted(to_level(&REGIONS, None, 2)), [(0, false), (2, false), (3, true), (10, false), (11, true)]);
        // Expand to Level 1 on c: c open, the `when` folded.
        assert_eq!(sorted(to_level(&REGIONS, Some(10), 1)), [(10, false), (11, true)]);
    }
}
