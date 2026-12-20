//! Rename a class, and the variables named after it: IntelliJ's
//! `AutomaticVariableRenamer` (Kotlin and Java) offers the variables and
//! parameters declared with the class (`topic: FollowableTopic`,
//! `val followableTopic = FollowableTopic(…)`, `List<FollowableTopic>
//! followableTopics`) whose names mention it, with names `NameSuggester`
//! makes from the class's new name.

/// A variable or parameter a class rename offers to rename.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Variable {
    /// Its name's position: 0-based line and UTF-16 column.
    pub line: u32,
    pub col: u32,
    pub name: String,
    /// Declared as a collection or array of the class (`List<Topic>`):
    /// named in the plural (`StringUtil.unpluralize` first).
    pub collection: bool,
}

/// `NameUtilCore.splitNameIntoWordList`: an identifier's words, split at
/// underscores, camel humps, runs of capitals (`URLEncoder` → `URL`,
/// `Encoder`) and digits.
pub fn split_words(name: &str) -> Vec<String> {
    let mut out = Vec::new();
    for part in name.split('_') {
        let chars: Vec<char> = part.chars().collect();
        let mut start = 0;
        while start < chars.len() {
            let next = next_word(&chars, start);
            out.push(chars[start..next].iter().collect());
            start = next;
        }
    }
    out
}

fn next_word(text: &[char], start: usize) -> usize {
    if !text[start].is_alphanumeric() {
        return start + 1;
    }
    let mut i = start;
    while i < text.len() && text[i].is_numeric() {
        i += 1;
    }
    if i > start {
        // Digits form a separate hump.
        return i;
    }
    while i < text.len() && text[i].is_uppercase() {
        i += 1;
    }
    if i > start + 1 {
        // Several capitals in a row form a hump.
        if i == text.len() || !text[i].is_alphabetic() {
            return i;
        }
        return i - 1;
    }
    if i == start {
        i += 1;
    }
    while i < text.len() && text[i].is_alphabetic() && !is_word_start(text, i) {
        i += 1;
    }
    i
}

fn is_word_start(text: &[char], i: usize) -> bool {
    let cur = text[i];
    if cur.is_uppercase() {
        if i > 0 && text[i - 1].is_uppercase() {
            // Not in the middle of an all-caps word.
            return text.get(i + 1).is_some_and(|c| c.is_lowercase());
        }
        return true;
    }
    if cur.is_numeric() {
        return true;
    }
    if !cur.is_alphabetic() {
        return false;
    }
    i == 0 || !text[i - 1].is_alphanumeric()
}

/// A run of the old class name's words (`first..=last`, empty when
/// `last < first`) that becomes a run of the new name's.
struct Change {
    old_first: isize,
    old_last: isize,
    new_first: isize,
    new_last: isize,
}

/// IntelliJ's `NameSuggester`: how the class name's words changed, and
/// a name made of them (`completionContext` → `completionResult` when
/// `CompletionContext` becomes `CompletionResult`) changing the same way.
pub struct NameSuggester {
    old: Vec<String>,
    new: Vec<String>,
    /// From right to left.
    changes: Vec<Change>,
    old_given: String,
    new_given: String,
}

impl NameSuggester {
    pub fn new(old_class: &str, new_class: &str) -> Self {
        let old = split_words(old_class);
        let new = split_words(new_class);
        let mut changes = Vec::new();
        let mut old_last_match = old.len() as isize;
        let mut new_last_match = new.len() as isize;
        for old_index in (0..old.len() as isize).rev() {
            let word = &old[old_index as usize];
            let matching = (0..new_last_match).rev().find(|&i| new[i as usize] == *word);
            if let Some(matching) = matching {
                if old_index + 1 < old_last_match || matching + 1 < new_last_match {
                    changes.push(Change { old_first: old_index + 1, old_last: old_last_match - 1, new_first: matching + 1, new_last: new_last_match - 1 });
                }
                old_last_match = old_index;
                new_last_match = matching;
            }
        }
        if old_last_match > 0 || new_last_match > 0 {
            changes.push(Change { old_first: 0, old_last: old_last_match - 1, new_first: 0, new_last: new_last_match - 1 });
        }
        Self { old, new, changes, old_given: old_class.to_owned(), new_given: new_class.to_owned() }
    }

    fn words(words: &[String], first: isize, last: isize) -> String {
        (first..=last).map(|i| words[i as usize].as_str()).collect()
    }

    /// The changes, left to right: (old words, new words).
    #[cfg(test)]
    fn changes(&self) -> Vec<(String, String)> {
        self.changes.iter().rev().map(|c| (Self::words(&self.old, c.old_first, c.old_last), Self::words(&self.new, c.new_first, c.new_last))).collect()
    }

    pub fn suggest(&self, name: &str) -> String {
        if self.old_given == name {
            return self.new_given.clone();
        }
        let words = split_words(name);
        let matches = self.matches(&words);
        if matches.is_empty() {
            return name.to_owned();
        }
        // By the first word replaced (later ones of the same start win, as
        // IntelliJ's `TreeMap` keyed on it).
        let mut replacements: std::collections::BTreeMap<isize, (isize, String)> = std::collections::BTreeMap::new();
        let matched = |i: isize| matches.iter().find(|(o, _)| *o == i).map(|(_, p)| *p);
        for change in &self.changes {
            let (first, last) = (change.old_first, change.old_last);
            let new_words = Self::words(&self.new, change.new_first, change.new_last);
            if last >= first {
                if (first..=last).all(|i| matched(i).is_some()) {
                    let property_first = matched(first).unwrap_or_default();
                    let replacement = decapitalize_probably(&new_words, &words[property_first as usize]);
                    replacements.insert(property_first, (matched(last).unwrap_or_default(), replacement));
                }
            } else {
                let before = matched(first).or_else(|| matched(last).map(|i| i + 1)).unwrap_or(words.len() as isize);
                replacements.insert(before, (before - 1, new_words));
            }
        }
        if replacements.is_empty() {
            return name.to_owned();
        }
        // Where each word starts, and where the one before it ends.
        let mut starts = Vec::with_capacity(words.len() + 1);
        let mut ends = vec![0];
        let mut pos = 0;
        for word in &words {
            let at = pos + name[pos..].find(word.as_str()).unwrap_or(0);
            starts.push(at);
            pos = at + word.len();
            ends.push(pos);
        }
        starts.push(name.len());
        let between = |i: usize| name.get(ends[i]..starts[i]).unwrap_or_default();
        let mut out = String::new();
        let mut current = 0;
        for (&first, (last, value)) in &replacements {
            let first = first as usize;
            for i in current..first {
                out.push_str(between(i));
                append_word(&mut out, &words[i]);
            }
            out.push_str(between(first));
            append_word(&mut out, value);
            current = (*last + 1) as usize;
        }
        for i in current..words.len() {
            out.push_str(between(i));
            append_word(&mut out, &words[i]);
        }
        out.push_str(between(words.len()));
        if out.is_empty() {
            return name.to_owned();
        }
        decapitalize_probably(&out, name)
    }

    /// (old class name word, name word) pairs, matched right to left.
    fn matches(&self, words: &[String]) -> Vec<(isize, isize)> {
        let mut class_index = self.old.len() as isize - 1;
        let mut matches = Vec::new();
        for i in (0..words.len()).rev() {
            let word = words[i].to_lowercase();
            if let Some(j) = (0..=class_index).rev().find(|&j| self.old[j as usize].to_lowercase() == word) {
                matches.push((j, i as isize));
                class_index = j - 1;
            }
        }
        matches
    }
}

fn append_word(out: &mut String, word: &str) {
    if out.chars().next_back().is_some_and(char::is_alphanumeric) {
        let mut chars = word.chars();
        if let Some(c) = chars.next() {
            out.extend(c.to_uppercase());
            out.push_str(chars.as_str());
            return;
        }
    }
    out.push_str(word);
}

/// The leading capitals of `word` lowered when `original` starts lower
/// case (`URLEncoder` → `urlEncoder`).
fn decapitalize_probably(word: &str, original: &str) -> String {
    if !original.chars().next().is_some_and(char::is_lowercase) {
        return word.to_owned();
    }
    let chars: Vec<char> = word.chars().collect();
    let mut out: Vec<char> = chars.clone();
    for i in 0..chars.len() {
        if chars[i].is_uppercase() && (i == 0 || i + 1 == chars.len() || !chars[i + 1].is_lowercase()) {
            out[i] = chars[i].to_lowercase().next().unwrap_or(chars[i]);
        } else {
            break;
        }
    }
    out.into_iter().collect()
}

/// `StringUtil.unpluralize` for the usual English endings; None when
/// the word isn't a plural.
fn unpluralize(word: &str) -> Option<String> {
    let lower = word.to_lowercase();
    if lower.ends_with("ies") && word.len() > 3 {
        return Some(format!("{}y", &word[..word.len() - 3]));
    }
    if ["sses", "xes", "zes", "ches", "shes"].iter().any(|e| lower.ends_with(e)) {
        return Some(word[..word.len() - 2].to_owned());
    }
    if lower.ends_with('s') && !lower.ends_with("ss") && word.len() > 1 {
        return Some(word[..word.len() - 1].to_owned());
    }
    None
}

/// `AutomaticRenamer.suggestNameForElement`: the name a variable gets when
/// `old_class` is renamed to `new_class`; the same name when nothing in
/// it changes.
pub fn suggest_name(variable: &Variable, old_class: &str, new_class: &str) -> String {
    let name = variable.name.as_str();
    if name == old_class {
        return new_class.to_owned();
    }
    if name.ends_with(new_class) {
        return name.to_owned();
    }
    let suggester = NameSuggester::new(old_class, new_class);
    match variable.collection.then(|| unpluralize(name)).flatten() {
        Some(singular) => super::name_suggestions::pluralize(&suggester.suggest(&singular)),
        None => suggester.suggest(name),
    }
}

/// Generic types whose single argument the variable holds many of:
/// Kotlin's `Collection`s and arrays, and Java's.
const COLLECTIONS: &[&str] = &[
    "List", "MutableList", "ArrayList", "LinkedList", "Set", "MutableSet", "HashSet", "LinkedHashSet", "SortedSet", "TreeSet", "Collection", "MutableCollection", "Array",
    "ArrayDeque", "Queue", "Deque", "PersistentList", "ImmutableList", "PersistentSet", "ImmutableSet",
];

fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// The identifier ending right before `end` (spaces skipped), and where it
/// starts.
fn identifier_before(line: &str, end: usize) -> Option<(usize, &str)> {
    let trimmed = line[..end].trim_end();
    let start = trimmed.char_indices().rev().take_while(|(_, c)| is_word_char(*c)).last().map(|(i, _)| i)?;
    let word = &trimmed[start..];
    (!word.starts_with(|c: char| c.is_numeric())).then_some((start, word))
}

/// The variable or parameter a Kotlin type's use at `at` (a byte offset in
/// `line`) declares: `name: …Type`, or `val name … = …Type…`.
fn kotlin_variable(line: &str, at: usize) -> Option<(usize, String, bool)> {
    // A type annotation: back over the type to its `:`.
    let before = &line[..at];
    let mut depth = 0i32;
    let mut colon = None;
    for (i, c) in before.char_indices().rev() {
        match c {
            '>' => depth += 1,
            '<' => depth -= 1,
            ':' if depth <= 0 => {
                colon = Some(i);
                break;
            }
            c if is_word_char(c) || matches!(c, '.' | '?' | ',' | ' ' | '\t' | '@') => {}
            _ => break,
        }
    }
    if let Some(colon) = colon {
        let ty = before[colon + 1..].trim();
        if let Some((start, name)) = identifier_before(line, colon) {
            // Not a class's supertype (`class A : Type`), nor a type
            // parameter's bound.
            let keyword = identifier_before(line, start).map(|(_, w)| w);
            let generic_bound = line[..start].trim_end().ends_with('<');
            if !matches!(keyword, Some("class" | "interface" | "object" | "fun")) && !generic_bound && !line[..start].trim_end().ends_with(')') {
                let collection = ty.strip_suffix('<').map(str::trim).is_some_and(|outer| COLLECTIONS.contains(&outer.rsplit('.').next().unwrap_or(outer)));
                return Some((start, name.to_owned(), collection));
            }
        }
        return None;
    }
    // An initializer: the last `val` / `var` before it with an `=` after.
    let mut found = None;
    for keyword in ["val ", "var "] {
        let mut from = 0;
        while let Some(i) = before[from..].find(keyword) {
            let k = from + i;
            from = k + keyword.len();
            if k > 0 && before[..k].chars().next_back().is_some_and(is_word_char) {
                continue;
            }
            let rest = &before[k + keyword.len()..];
            let name_len = rest.trim_start().chars().take_while(|c| is_word_char(*c)).map(char::len_utf8).sum::<usize>();
            let name_start = k + keyword.len() + (rest.len() - rest.trim_start().len());
            if name_len > 0 && before[name_start + name_len..].contains('=') && found.is_none_or(|(s, _): (usize, usize)| s < name_start) {
                found = Some((name_start, name_len));
            }
        }
    }
    found.map(|(start, len)| (start, line[start..start + len].to_owned(), false))
}

/// The variable or parameter a Java type's use at `at`..`end` declares:
/// `Type name`, `List<Type> names`, `Type[] names`.
fn java_variable(line: &str, at: usize, end: usize) -> Option<(usize, String, bool)> {
    let mut rest = &line[end..];
    let mut collection = false;
    // Closing a generic type's argument: `List<Type>`.
    let before = line[..at].trim_end();
    if let Some(outer) = before.strip_suffix('<') {
        let outer = outer.trim_end();
        let outer = &outer[outer.rfind(|c: char| !is_word_char(c) && c != '.').map_or(0, |i| i + 1)..];
        collection = COLLECTIONS.contains(&outer.rsplit('.').next().unwrap_or(outer));
        rest = rest.trim_start().strip_prefix('>')?;
    }
    let trimmed = rest.trim_start();
    let (arrays, after) = {
        let mut s = trimmed;
        let mut n = 0;
        while let Some(t) = s.strip_prefix("[]") {
            s = t.trim_start();
            n += 1;
        }
        (n, s)
    };
    if after.len() == rest.len() {
        return None;
    }
    let name_len = after.chars().take_while(|c| is_word_char(*c)).map(char::len_utf8).sum::<usize>();
    if name_len == 0 || after.starts_with(|c: char| c.is_numeric()) {
        return None;
    }
    let next = after[name_len..].trim_start();
    if !(next.is_empty() || next.starts_with(['=', ';', ',', ')', ':'])) {
        return None;
    }
    let name = &after[..name_len];
    if matches!(name, "extends" | "implements" | "instanceof" | "throws") {
        return None;
    }
    let start = line.len() - after.len();
    Some((start, name.to_owned(), collection || arrays > 0))
}

/// The variable or parameter declared with the class name at `col` of
/// `line` (a use of the class), whose name mentions `old_class` and isn't
/// `new_class` already; Kotlin's when `kotlin`, Java's otherwise.
pub fn declared_with(line_text: &str, line: u32, col: u32, old_class: &str, new_class: &str, kotlin: bool) -> Option<Variable> {
    let at = byte_of(line_text, col)?;
    let len = line_text[at..].chars().take_while(|c| is_word_char(*c)).map(char::len_utf8).sum::<usize>();
    if len == 0 {
        return None;
    }
    let (start, name, collection) = if kotlin { kotlin_variable(line_text, at)? } else { java_variable(line_text, at, at + len)? };
    if name.eq_ignore_ascii_case(new_class) || !name.to_lowercase().contains(&old_class.to_lowercase()) {
        return None;
    }
    let col = line_text[..start].encode_utf16().count() as u32;
    Some(Variable { line, col, name, collection })
}

fn byte_of(line: &str, col: u32) -> Option<usize> {
    let mut units = 0;
    for (i, c) in line.char_indices() {
        if units >= col as usize {
            return Some(i);
        }
        units += c.len_utf16();
    }
    (units == col as usize).then_some(line.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn changes(old: &str, new: &str) -> Vec<(String, String)> {
        NameSuggester::new(old, new).changes()
    }

    fn pairs(list: &[(&str, &str)]) -> Vec<(String, String)> {
        list.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect()
    }

    #[test]
    fn finds_how_the_class_name_changed() {
        // IntelliJ's NameSuggesterTest.testChanges1–8.
        assert_eq!(changes("NameSuggesterTest", "NameUnifierTest"), pairs(&[("Suggester", "Unifier")]));
        assert_eq!(changes("CompletionContext", "CompletionResult"), pairs(&[("Context", "Result")]));
        assert_eq!(changes("CodeCompletionContext", "CompletionResult"), pairs(&[("Code", ""), ("Context", "Result")]));
        assert_eq!(changes("A", "B"), pairs(&[("A", "B")]));
        assert_eq!(changes("PsiManager", "PsiManagerImpl"), pairs(&[("", "Impl")]));
        assert_eq!(changes("IBase", "IMain"), pairs(&[("Base", "Main")]));
        assert_eq!(changes("FooBarBazAbaCaba", "FooAbaBazBarCaba"), pairs(&[("BarBaz", ""), ("", "BazBar")]));
        assert_eq!(changes("FooBar", "BarFoo"), pairs(&[("Foo", ""), ("", "Foo")]));
    }

    #[test]
    fn suggests_names_as_intellij() {
        // IntelliJ's NameSuggesterTest.testSuggestions1–38 and the prefixes.
        let cases = [
            ("NameSuggesterTest", "NameUnifierTest", "suggester", "unifier"),
            ("CompletionContext", "CompletionResult", "completionContext", "completionResult"),
            ("CompletionContext", "CompletionResult", "context", "result"),
            ("CompletionContext", "CompletionResult", "codeCompletionContext", "codeCompletionResult"),
            ("CodeCompletionContext", "CompletionResult", "codeCompletionContext", "completionResult"),
            ("CodeCompletionContext", "CompletionResult", "context", "result"),
            ("CodeCompletionContext", "CompletionResult", "contextWithAdvances", "resultWithAdvances"),
            ("CodeCompletionContext", "CompletionResult", "_context", "_result"),
            ("CodeCompletionContext", "CompletionResult", "p_context", "p_result"),
            ("IBase", "IMain", "base", "main"),
            ("Descriptor", "BasicDescriptor", "descriptor", "basicDescriptor"),
            ("Provider", "ObjectProvider", "provider", "objectProvider"),
            ("SimpleModel", "Model", "simpleModel", "model"),
            ("ConfigItem", "Config", "item", "item"),
            ("Transaction", "TransactionPolicy", "transaction", "transactionPolicy"),
            ("Transaction", "TransactionPolicyHandler", "transaction", "transactionPolicyHandler"),
            ("Transaction", "StrictTransactionPolicyHandler", "transaction", "strictTransactionPolicyHandler"),
            ("Foo", "FooTask", "fooImpl", "fooTaskImpl"),
            ("Foo", "FooTask", "implFoo", "implFooTask"),
            ("Foo", "TaskFoo", "fooImpl", "taskFooImpl"),
            ("Foo", "TaskFoo", "implFoo", "implTaskFoo"),
            ("Foo", "FooBar", "someFooAwesome", "someFooBarAwesome"),
            ("Foo", "FooBarBaz", "someFooAwesome", "someFooBarBazAwesome"),
            ("FooBar", "FooBarBaz", "someFooBarAwesome", "someFooBarBazAwesome"),
            ("FooBar", "Foo", "someFooBarAwesome", "someFooAwesome"),
            ("FooBarBaz", "FooBar", "someFooBarBazAwesome", "someFooBarAwesome"),
            ("FooBarBaz", "AbaBarCaba", "someFooBarBazAwesome", "someAbaBarCabaAwesome"),
            ("FooBarBaz", "Baz", "someFooBarBazAwesome", "someBazAwesome"),
            ("FooBarBaz", "Bar", "someFooBarBazAwesome", "someBarAwesome"),
            ("FooBarBaz", "FooAbaBaz", "someFooBarBazAwesome", "someFooAbaBazAwesome"),
            ("Foo", "BarFoo", "someFooAwesome", "someBarFooAwesome"),
            ("FooBar", "BazFooBar", "someFooBarAwesome", "someBazFooBarAwesome"),
            ("FooBar", "BarFoo", "someFooBarAwesome", "someBarFooAwesome"),
            ("FooBarBazAbaCaba", "FooAbaBazBarCaba", "someFooBarBazAbaCabaAwesome", "someFooAbaBazBarCabaAwesome"),
            ("Foo", "Bar", "someFooAwesome", "someBarAwesome"),
            ("FooBar", "FooBarBaz", "someBarAwesome", "someBarBazAwesome"),
            ("BarBaz", "FooBarBaz", "someBarAwesome", "someFooBarAwesome"),
            ("Bar", "FooBarBaz", "someBarAwesome", "someFooBarBazAwesome"),
            ("ClassA", "QClassA", "classA", "qClassA"),
            ("Encoder", "URLEncoder", "encoder", "urlEncoder"),
        ];
        for (old, new, name, expected) in cases {
            assert_eq!(NameSuggester::new(old, new).suggest(name), expected, "{old} → {new}: {name}");
        }
    }

    #[test]
    fn splits_names_into_words() {
        assert_eq!(split_words("URLEncoder"), ["URL", "Encoder"]);
        assert_eq!(split_words("p_context"), ["p", "context"]);
        assert_eq!(split_words("base64Value"), ["base", "64", "Value"]);
        assert_eq!(split_words("followableTopic"), ["followable", "Topic"]);
    }

    fn kotlin(line: &str, class: &str) -> Option<Variable> {
        let col = line.find(class).unwrap() as u32;
        declared_with(line, 3, col, "FollowableTopic", "FollowedTopic", true)
    }

    #[test]
    fn finds_kotlin_variables_declared_with_the_class() {
        let v = kotlin("    val followableTopic: FollowableTopic,", "FollowableTopic,").unwrap();
        assert_eq!((v.line, v.col, v.name.as_str(), v.collection), (3, 8, "followableTopic", false));
        assert_eq!(suggest_name(&v, "FollowableTopic", "FollowedTopic"), "followedTopic");
        let v = kotlin("fun f(topics: List<FollowableTopic>, followableTopics: List<FollowableTopic>)", "FollowableTopic>)").unwrap();
        assert_eq!((v.name.as_str(), v.collection), ("followableTopics", true));
        assert_eq!(suggest_name(&v, "FollowableTopic", "FollowedTopic"), "followedTopics");
        let v = kotlin("        val followableTopic = FollowableTopic(topic, true)", "FollowableTopic(").unwrap();
        assert_eq!(v.name, "followableTopic");
        let v = kotlin("    items { followableTopic: FollowableTopic ->", "FollowableTopic ->").unwrap();
        assert_eq!(v.name, "followableTopic");
        // Names not mentioning the class, supertypes, return types.
        assert_eq!(kotlin("fun f(topic: FollowableTopic)", "FollowableTopic)"), None);
        assert_eq!(kotlin("class FollowableTopicX : FollowableTopic()", "FollowableTopic()"), None);
        assert_eq!(kotlin("fun followableTopic(): FollowableTopic", "FollowableTopic"), None);
        let v = kotlin("    val followableTopics: Map<String, FollowableTopic>", "FollowableTopic>").unwrap();
        assert_eq!((v.name.as_str(), v.collection), ("followableTopics", false));
        assert_eq!(kotlin("val followedTopic: FollowableTopic", "FollowableTopic"), None);
    }

    #[test]
    fn finds_java_variables_declared_with_the_class() {
        let java = |line: &str, class_at: &str| declared_with(line, 0, line.find(class_at).unwrap() as u32, "Topic", "Subject", false);
        let v = java("    Topic topic = new Topic();", "Topic topic").unwrap();
        assert_eq!((v.col, v.name.as_str(), v.collection), (10, "topic", false));
        let v = java("void f(List<Topic> topics, int n) {", "Topic>").unwrap();
        assert_eq!((v.name.as_str(), v.collection), ("topics", true));
        assert_eq!(suggest_name(&v, "Topic", "Subject"), "subjects");
        let v = java("Topic[] mainTopics;", "Topic[]").unwrap();
        assert_eq!((v.name.as_str(), v.collection), ("mainTopics", true));
        assert_eq!(suggest_name(&v, "Topic", "Subject"), "mainSubjects");
        assert_eq!(java("Topic topic() {", "Topic"), None);
        assert_eq!(java("x = new Topic(topic);", "Topic("), None);
    }
}
