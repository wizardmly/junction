//! Navigate › Navigate in File › Custom Folding… (Ctrl+Alt+.), as IntelliJ's
//! `CustomFoldingRegionsPopup`: the file's custom regions (`//region Name`)
//! in order, each indented three spaces per region around it.

/// A region: first line, last line, name.
pub type Region = (usize, usize, String);

/// The popup's rows: each region's first line and its indented name.
pub fn popup_rows(regions: &[Region]) -> Vec<(usize, String)> {
    let mut sorted: Vec<&Region> = regions.iter().collect();
    sorted.sort_by_key(|r| r.0);
    let mut around: Vec<usize> = Vec::new();
    sorted
        .into_iter()
        .map(|(start, end, name)| {
            // `orderByPosition`: regions ending before this one starts are
            // no longer around it.
            while around.last().is_some_and(|&last| *start > last) {
                around.pop();
            }
            let row = (*start, format!("{}{name}", "   ".repeat(around.len())));
            around.push(*end);
            row
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nested_regions_are_indented_under_their_parent() {
        let regions = vec![
            (10, 20, "Helpers".to_owned()),
            (1, 8, "Getters".to_owned()),
            (3, 5, "Inner".to_owned()),
            (12, 14, "Deep".to_owned()),
            (15, 18, "Deep 2".to_owned()),
        ];
        assert_eq!(
            popup_rows(&regions),
            vec![
                (1, "Getters".to_owned()),
                (3, "   Inner".to_owned()),
                (10, "Helpers".to_owned()),
                (12, "   Deep".to_owned()),
                (15, "   Deep 2".to_owned()),
            ]
        );
    }
}
