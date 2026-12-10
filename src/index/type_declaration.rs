//! Go to Type Declaration (Ctrl+Shift+B, ⇧⌘B on macOS), as IntelliJ's
//! GotoTypeDeclarationAction: from a variable, parameter, property, field
//! or function (its declaration or a use) to the class its type names.
//! Here, by the declaration's text: the type written after its name
//! (`val dao: NewsDao`, `fun load(): Flow<…>`, TypeScript, Swift, Rust,
//! Python annotations) or before it (Java's `NewsDao dao`, `Flow<…> load()`),
//! else a constructor call it is initialized with (`val repo = Repo()`,
//! `var repo = new Repo()`). Its outermost type: `Flow` in
//! `Flow<List<News>>`, as IntelliJ goes to.

use std::ops::Range;

use super::lang::Lang;

fn is_ident(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '$'
}

/// Java words that come before a name without being its type.
const JAVA_NOT_TYPES: &[&str] = &[
    "var", "void", "int", "long", "short", "byte", "char", "boolean", "float", "double", "return", "new", "public", "private", "protected", "static", "final",
    "abstract", "synchronized", "native", "transient", "volatile", "default", "class", "interface", "enum", "record", "throw", "else", "case",
];

/// Where the type of the declaration named at `name` is written in
/// `text`: the offset of its (outermost, last-qualified) type name, for
/// Go to Declaration to resolve as the file imports it. None when the
/// declaration doesn't write one.
pub fn declared_type_at(lang: Lang, text: &str, name: Range<usize>) -> Option<usize> {
    let mut after = skip_spaces(text, name.end);
    // A function: its parameter list, then the return type.
    if text[after..].starts_with('(') {
        after = skip_spaces(text, matching_close(text, after)? + 1);
    }
    if lang == Lang::Java {
        if let Some(ty) = java_type_before(text, name.start) {
            return Some(ty);
        }
    } else if let Some(ty) = text[after..].strip_prefix(':').filter(|rest| !rest.starts_with(':')).and_then(|_| type_name(text, after + 1)) {
        return Some(ty);
    }
    constructed(text, after)
}

fn skip_spaces(text: &str, mut at: usize) -> usize {
    while let Some(c) = text[at..].chars().next().filter(|c| *c == ' ' || *c == '\t') {
        at += c.len_utf8();
    }
    at
}

/// The `)` closing the `(` at `open`.
fn matching_close(text: &str, open: usize) -> Option<usize> {
    let mut depth = 0i32;
    for (i, b) in text.bytes().enumerate().skip(open) {
        match b {
            b'(' => depth += 1,
            b')' => {
                depth -= 1;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
        if i - open > 4000 {
            break;
        }
    }
    None
}

/// The type written from `at` on: past annotations and `suspend`, the last
/// segment of `a.b.Type` before its type arguments. None for a function
/// type, `(A) -> B`.
fn type_name(text: &str, at: usize) -> Option<usize> {
    let mut at = skip_spaces(text, at);
    loop {
        let rest = &text[at..];
        if let Some(annotation) = rest.strip_prefix('@') {
            let len = annotation.find(|c: char| !(is_ident(c) || c == '.' || c == ':')).unwrap_or(annotation.len());
            at = skip_spaces(text, at + 1 + len);
        } else if rest.starts_with("suspend ") {
            at = skip_spaces(text, at + "suspend ".len());
        } else {
            break;
        }
    }
    let mut segment = None;
    let mut i = at;
    for c in text[at..].chars() {
        if is_ident(c) {
            segment.get_or_insert(i);
        } else if c == '.' && segment.is_some() {
            segment = None;
        } else {
            break;
        }
        i += c.len_utf8();
    }
    segment.filter(|s| text[*s..].starts_with(|c: char| c.is_alphabetic() || c == '_'))
}

/// Java's type before the name: `Flow<List<News>> load`, `String[] args`,
/// `Object... values`, `a.b.Type name`.
fn java_type_before(text: &str, name: usize) -> Option<usize> {
    let bytes = text.as_bytes();
    let mut i = name;
    let back = |i: &mut usize| {
        while *i > 0 && matches!(bytes[*i - 1], b' ' | b'\t' | b'\n' | b'\r') {
            *i -= 1;
        }
    };
    back(&mut i);
    // Varargs and arrays.
    loop {
        if text[..i].ends_with("...") {
            i -= 3;
        } else if text[..i].ends_with(']') {
            i = text[..i].rfind('[')?;
        } else {
            break;
        }
        back(&mut i);
    }
    // Type arguments.
    if text[..i].ends_with('>') {
        let mut depth = 0i32;
        loop {
            if i == 0 {
                return None;
            }
            i -= 1;
            match bytes[i] {
                b'>' => depth += 1,
                b'<' => {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                }
                b';' | b'{' | b'}' | b'(' | b'=' => return None,
                _ => {}
            }
        }
        back(&mut i);
    }
    let end = i;
    let start = text[..end].rfind(|c: char| !is_ident(c)).map_or(0, |p| p + 1);
    let word = &text[start..end];
    (!word.is_empty() && word.starts_with(|c: char| c.is_alphabetic() || c == '_') && !JAVA_NOT_TYPES.contains(&word)).then_some(start)
}

/// `= Repo(…)`, `= new Repo<>(…)`: the class constructed.
fn constructed(text: &str, at: usize) -> Option<usize> {
    let rest = text[at..].strip_prefix('=').filter(|r| !r.starts_with('='))?;
    let mut at = skip_spaces(text, text.len() - rest.len());
    if text[at..].starts_with("new ") {
        at = skip_spaces(text, at + 4);
    }
    let ty = type_name(text, at)?;
    let end = ty + text[ty..].find(|c: char| !is_ident(c)).unwrap_or(text.len() - ty);
    let next = skip_spaces(text, end);
    (text[ty..].starts_with(char::is_uppercase) && (text[next..].starts_with('(') || text[next..].starts_with('<'))).then_some(ty)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ty(lang: Lang, text: &str, name: &str) -> Option<String> {
        let start = text.find(name).unwrap();
        declared_type_at(lang, text, start..start + name.len()).map(|at| text[at..].chars().take_while(|c| is_ident(*c)).collect())
    }

    #[test]
    fn kotlin_types_after_the_name() {
        let k = Lang::Kotlin;
        assert_eq!(ty(k, "class A(\n    private val newsDao: NewsDao,\n)", "newsDao").as_deref(), Some("NewsDao"));
        assert_eq!(ty(k, "    fun load(query: Query = Query()): Flow<List<News>> =", "load").as_deref(), Some("Flow"));
        assert_eq!(ty(k, "val x: com.example.Repo? = null", "x").as_deref(), Some("Repo"));
        assert_eq!(ty(k, "val dao: @Ann Dao", "dao").as_deref(), Some("Dao"));
        assert_eq!(ty(k, "val f: (Int) -> Unit = {}", "f"), None);
        assert_eq!(ty(k, "val repo = Repo(dao)", "repo").as_deref(), Some("Repo"));
        assert_eq!(ty(k, "val names = listOf(1)", "names"), None);
        assert_eq!(ty(k, "fun save() {", "save"), None);
        assert_eq!(ty(k, "val map = mutableMapOf<String, Int>()", "map"), None);
        // TypeScript, Swift, Rust, Python annotations.
        assert_eq!(ty(Lang::Rust, "let repo: Repo = make();", "repo").as_deref(), Some("Repo"));
    }

    #[test]
    fn java_types_before_the_name() {
        let j = Lang::Java;
        assert_eq!(ty(j, "    private final NewsDao newsDao;", "newsDao").as_deref(), Some("NewsDao"));
        assert_eq!(ty(j, "    public Flow<List<News>> load(Query query) {", "load").as_deref(), Some("Flow"));
        assert_eq!(ty(j, "void run(String[] args, Object... rest)", "args").as_deref(), Some("String"));
        assert_eq!(ty(j, "void run(String[] args, Object... rest)", "rest").as_deref(), Some("Object"));
        assert_eq!(ty(j, "com.example.Repo repo;", "repo").as_deref(), Some("Repo"));
        assert_eq!(ty(j, "    var repo = new Repo<>(dao);", "repo").as_deref(), Some("Repo"));
        assert_eq!(ty(j, "    int count = 0;", "count"), None);
        assert_eq!(ty(j, "    public void save() {", "save"), None);
    }
}
