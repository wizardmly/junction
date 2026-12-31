//! Settings › Editor › Font's sample text, IntelliJ's `FontPreviewService`.

use std::ops::Range;

use gpui_kit::{FontWeight, HighlightStyle, SharedString, StyledText};

const TEXT: &str = "{name} is an <bold>Integrated
Development Environment (IDE)</bold> designed
to maximize productivity. It provides
<bold>clever code completion, static code
analysis, and refactorings,</bold> and lets
you focus on the bright side of
software development making
it an enjoyable experience.

Default:
abcdefghijklmnopqrstuvwxyz
ABCDEFGHIJKLMNOPQRSTUVWXYZ
0123456789 (){}[]
+ - * / = .,;:!? #&$%@|^

<bold>Bold:
abcdefghijklmnopqrstuvwxyz
ABCDEFGHIJKLMNOPQRSTUVWXYZ
0123456789 (){}[]
+ - * / = .,;:!? #&$%@|^</bold>

<!-- -- != := === >= >- >=> |-> -> <$>
</> #[ |||> |= ~@";

/// The sample without its `<bold>` marks, and the ranges they were around.
fn sample(name: &str) -> (String, Vec<Range<usize>>) {
    let source = TEXT.replace("{name}", name);
    let (mut text, mut bold) = (String::new(), Vec::new());
    for (i, piece) in source.split("<bold>").enumerate() {
        match piece.split_once("</bold>").filter(|_| i > 0) {
            Some((inside, after)) => {
                bold.push(text.len()..text.len() + inside.len());
                text.push_str(inside);
                text.push_str(after);
            }
            None => text.push_str(piece),
        }
    }
    (text, bold)
}

pub fn preview(name: &str) -> StyledText {
    let (text, bold) = sample(name);
    let style = HighlightStyle { font_weight: Some(FontWeight::BOLD), ..Default::default() };
    StyledText::new(SharedString::from(text)).with_highlights(bold.into_iter().map(move |range| (range, style)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bold_marks_become_ranges() {
        let (text, bold) = sample("Junction Studio");
        assert!(text.starts_with("Junction Studio is an Integrated\n"));
        assert!(!text.contains("bold>"));
        // The ligature line's own angle brackets stay.
        assert!(text.ends_with("<!-- -- != := === >= >- >=> |-> -> <$>\n</> #[ |||> |= ~@"));
        let bold: Vec<&str> = bold.into_iter().map(|r| &text[r]).collect();
        assert_eq!(bold.len(), 3);
        assert_eq!(bold[0], "Integrated\nDevelopment Environment (IDE)");
        assert!(bold[2].starts_with("Bold:\n") && bold[2].ends_with("|^"));
    }
}
