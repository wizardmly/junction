//! Replace's Preserve Case, as IntelliJ's
//! `PreserveCaseUtil.replaceWithCaseRespect`.

/// `replacement` in the case of the text it replaces.
pub fn replace_with_case_respect(replacement: &str, found: &str) -> String {
    let (Some(first), Some(head)) = (found.chars().next(), replacement.chars().next()) else {
        return replacement.to_owned();
    };
    let mut out: String = if first.is_uppercase() { head.to_uppercase().collect() } else { head.to_lowercase().collect() };
    let tail = &replacement[head.len_utf8()..];
    if tail.is_empty() {
        return out;
    }
    let found_tail = &found[first.len_utf8()..];
    if found_tail.is_empty() {
        out.push_str(tail);
        return out;
    }
    let letters = |s: &str, f: fn(char) -> bool| s.chars().filter(|c| c.is_alphabetic()).all(f);
    let replacement_lower = letters(tail, char::is_lowercase);
    let replacement_upper = letters(tail, char::is_uppercase);
    // With no letter after the first, the first one decides.
    let checked = found_tail.chars().any(char::is_alphabetic);
    let found_upper = if checked { letters(found_tail, char::is_uppercase) } else { first.is_uppercase() };
    let found_lower = if checked { letters(found_tail, char::is_lowercase) } else { first.is_lowercase() };
    if found_upper && (replacement_lower || !replacement_upper) {
        out.push_str(&tail.to_uppercase());
    } else if found_lower && (replacement_lower || replacement_upper) {
        out.push_str(&tail.to_lowercase());
    } else {
        out.push_str(tail);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn follows_the_found_case() {
        for (replacement, found, expected) in [
            ("bar", "foo", "bar"),
            ("bar", "Foo", "Bar"),
            ("bar", "FOO", "BAR"),
            ("Bar", "foo", "bar"),
            ("fooBar", "Item", "FooBar"),
            ("fooBar", "item", "fooBar"),
            ("fooBar", "ITEM", "FOOBAR"),
            ("bar", "F", "Bar"),
            ("x", "Foo", "X"),
            ("", "Foo", ""),
        ] {
            assert_eq!(replace_with_case_respect(replacement, found), expected, "{replacement} for {found}");
        }
    }
}
