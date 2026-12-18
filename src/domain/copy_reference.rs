//! Copy Reference (IntelliJ's `CopyReferenceAction`, Ctrl+Alt+Shift+C): the
//! qualified name of a Java / Kotlin declaration as `JavaQualifiedNameProvider`
//! and `KotlinQualifiedNameProvider` write it — `pkg.Outer.Inner` for a
//! type, `pkg.Owner#member` for a method or field, a Kotlin property by its
//! getter (`#getName`) and a top-level Kotlin declaration in its file facade
//! (`pkg.UtilsKt#name`).

/// A class, object or companion the declaration is in, outermost first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Scope {
    pub name: String,
    /// A Kotlin `companion object`: its fields live in the outer class.
    pub companion: bool,
}

/// What is named.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Decl {
    /// A class, interface, enum, record, object, type alias or Kotlin enum
    /// entry: `pkg.Outer.Name`.
    Type(String),
    /// A method, constructor, field or Java enum constant: `pkg.Owner#name`.
    Member(String),
    /// A Kotlin property: its getter, or its field when it has no getter
    /// (`private`, `const`, `@JvmField`).
    Property { name: String, field: bool },
}

/// The qualified name of `decl` declared in `scopes` of a file in
/// `package`; `facade` is a Kotlin file's facade class (`UtilsKt`), which
/// holds its top-level functions and properties.
pub fn qualified_name(package: &str, facade: Option<&str>, scopes: &[Scope], decl: &Decl) -> Option<String> {
    let join = |names: &[&str]| -> String {
        let mut all: Vec<&str> = Vec::new();
        if !package.is_empty() {
            all.push(package);
        }
        all.extend_from_slice(names);
        all.join(".")
    };
    let names: Vec<&str> = scopes.iter().map(|s| s.name.as_str()).collect();
    match decl {
        Decl::Type(name) => {
            let mut names = names;
            names.push(name);
            Some(join(&names))
        }
        Decl::Member(name) | Decl::Property { name, .. } => {
            let mut owner = names;
            let member = match decl {
                Decl::Property { name, field: true } => {
                    // A companion's fields are static fields of its class.
                    if scopes.last().is_some_and(|s| s.companion) {
                        owner.pop();
                    }
                    name.clone()
                }
                Decl::Property { name, field: false } => getter_name(name),
                _ => name.clone(),
            };
            let owner = if owner.is_empty() { join(&[facade?]) } else { join(&owner) };
            Some(format!("{owner}#{member}"))
        }
    }
}

/// Kotlin's getter name for a property (`JvmAbi.getterName`): `isOpen`
/// stays, `name` becomes `getName`.
pub fn getter_name(name: &str) -> String {
    let b = name.as_bytes();
    if name.starts_with("is") && b.len() > 2 && !b[2].is_ascii_lowercase() {
        return name.to_owned();
    }
    let mut chars = name.chars();
    match chars.next() {
        Some(c) => format!("get{}{}", c.to_ascii_uppercase(), chars.as_str()),
        None => "get".into(),
    }
}

/// A Kotlin file's facade class: `@file:JvmName("Name")`, else the file's
/// name capitalized with `Kt` (`string_utils.kt` → `String_utilsKt`).
pub fn kotlin_facade(file_name: &str, text: &str) -> String {
    for line in text.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("@file:JvmName(") {
            if let Some(name) = rest.split('"').nth(1).filter(|n| !n.is_empty()) {
                return name.to_owned();
            }
        }
        if line.starts_with("package ") || line.starts_with("import ") {
            break;
        }
    }
    let stem = file_name.rsplit('/').next().unwrap_or(file_name);
    let stem = stem.strip_suffix(".kt").unwrap_or(stem);
    let mut out: String = stem.chars().map(|c| if c.is_alphanumeric() || c == '_' || c == '$' { c } else { '_' }).collect();
    if let Some(first) = out.get(..1) {
        let upper = first.to_ascii_uppercase();
        out.replace_range(..1, &upper);
    }
    out.push_str("Kt");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scope(name: &str) -> Scope {
        Scope { name: name.into(), companion: false }
    }

    #[test]
    fn names_types_and_members_as_intellij() {
        let scopes = [scope("Outer"), scope("Inner")];
        assert_eq!(qualified_name("a.b", None, &scopes, &Decl::Type("Deep".into())).as_deref(), Some("a.b.Outer.Inner.Deep"));
        assert_eq!(qualified_name("a.b", None, &scopes[..1], &Decl::Member("run".into())).as_deref(), Some("a.b.Outer#run"));
        assert_eq!(qualified_name("", None, &[], &Decl::Type("Main".into())).as_deref(), Some("Main"));
        // A Java member outside a class has no name.
        assert_eq!(qualified_name("a", None, &[], &Decl::Member("f".into())), None);
    }

    #[test]
    fn names_kotlin_properties_by_getter_and_top_level_by_facade() {
        let cls = [scope("Cls")];
        let property = |name: &str, field| Decl::Property { name: name.into(), field };
        assert_eq!(qualified_name("p", None, &cls, &property("name", false)).as_deref(), Some("p.Cls#getName"));
        assert_eq!(qualified_name("p", None, &cls, &property("isOpen", false)).as_deref(), Some("p.Cls#isOpen"));
        assert_eq!(qualified_name("p", None, &cls, &property("island", false)).as_deref(), Some("p.Cls#getIsland"));
        assert_eq!(qualified_name("p", None, &cls, &property("secret", true)).as_deref(), Some("p.Cls#secret"));
        let companion = [scope("Cls"), Scope { name: "Companion".into(), companion: true }];
        assert_eq!(qualified_name("p", None, &companion, &property("MAX", true)).as_deref(), Some("p.Cls#MAX"));
        assert_eq!(qualified_name("p", None, &companion, &property("count", false)).as_deref(), Some("p.Cls.Companion#getCount"));
        assert_eq!(qualified_name("p", None, &companion, &Decl::Member("create".into())).as_deref(), Some("p.Cls.Companion#create"));
        assert_eq!(qualified_name("p", Some("UtilsKt"), &[], &Decl::Member("top".into())).as_deref(), Some("p.UtilsKt#top"));
        assert_eq!(qualified_name("p", Some("UtilsKt"), &[], &property("version", false)).as_deref(), Some("p.UtilsKt#getVersion"));
    }

    #[test]
    fn finds_the_kotlin_file_facade() {
        assert_eq!(kotlin_facade("app/src/Utils.kt", "package a\nfun f() {}\n"), "UtilsKt");
        assert_eq!(kotlin_facade("string-utils.kt", ""), "String_utilsKt");
        assert_eq!(kotlin_facade("Utils.kt", "@file:JvmName(\"StringUtil\")\npackage a\n"), "StringUtil");
    }
}
