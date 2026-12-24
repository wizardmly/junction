//! Kotlin's short string templates, `"$name"`, as completion sees them:
//! `$name.member` is only text after the name, but what is typed there is
//! completed as in `${name.member}`, and the braces come with the pick
//! (IntelliJ's `StringTemplateCompletion`).

/// `$name` or `$name.member.member`, typed as far as the caret.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShortTemplate {
    /// Right after the `$`: where the `{` goes.
    pub start: usize,
    pub caret: usize,
}

impl ShortTemplate {
    /// The one the caret is in or right after. Whether the `$` is in a
    /// string isn't looked at.
    pub fn at(text: &str, caret: usize) -> Option<Self> {
        let typed = |c: char| c.is_alphanumeric() || c == '_' || c == '.';
        let start = text[..caret].trim_end_matches(typed).len();
        if !text[..start].ends_with('$') {
            return None;
        }
        let mut names = text[start..caret].rsplit('.');
        let name = |n: &str| !n.starts_with(|c: char| c.is_ascii_digit());
        let last = names.next()?;
        (name(last) && names.all(|n| !n.is_empty() && name(n))).then_some(Self { start, caret })
    }

    /// The text with the template in braces; the caret, one further, is
    /// before the closing one.
    pub fn braced(&self, text: &str) -> String {
        format!("{}{{{}}}{}", &text[..self.start], &text[self.start..self.caret], &text[self.caret..])
    }

    /// Whether a plain name picked there needs the braces: a member does,
    /// and one the text after it would join.
    pub fn needs_braces(&self, text: &str) -> bool {
        text[self.start..self.caret].contains('.') || text[self.caret..].starts_with(|c: char| c.is_alphanumeric() || c == '_')
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(text: &str) -> Option<(String, bool)> {
        let caret = text.find('|').unwrap();
        let text = text.replacen('|', "", 1);
        ShortTemplate::at(&text, caret).map(|t| (t.braced(&text), t.needs_braces(&text)))
    }

    #[test]
    fn names_and_members() {
        assert_eq!(at("\"a $na|\""), Some(("\"a ${na}\"".into(), false)));
        assert_eq!(at("\"$|\""), Some(("\"${}\"".into(), false)));
        assert_eq!(at("\"$|word\""), Some(("\"${}word\"".into(), true)));
        assert_eq!(at("\"$a.|\""), Some(("\"${a.}\"".into(), true)));
        assert_eq!(at("\"$a.b.c| d\""), Some(("\"${a.b.c} d\"".into(), true)));
        assert_eq!(at("\"$名.长|\""), Some(("\"${名.长}\"".into(), true)));
    }

    #[test]
    fn text_after_a_template() {
        for text in ["\"$a. b|\"", "\"$a.1|\"", "\"$a..|\"", "\"$1|\"", "\"$.a|\"", "\"${a}.b|\"", "\"a.b|\"", "\"$a\n.b|\"", "\"$a?.|\""] {
            assert_eq!(at(text), None, "{text}");
        }
    }
}
