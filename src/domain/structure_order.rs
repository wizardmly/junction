//! The order of File Structure's rows under IntelliJ's sorters
//! (`FileStructurePopup`'s gear): By Visibility (`VisibilitySorter`,
//! Kotlin's `KotlinVisibilitySorter`) and Alphabetically
//! (`Sorter.ALPHA_SORTER`). Each sorts a declaration's siblings only, the
//! visibility first when both are on; with neither the source order stays.

/// A declaration in source order: its container's index, its name and
/// visibility rank (1 = most visible).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Node {
    pub parent: Option<usize>,
    pub name: String,
    pub access: u8,
    /// A member the container inherits (File Structure's Inherited members).
    pub inherited: bool,
    /// The visibility icon after its own (Kotlin and Java only).
    pub visibility: Option<Visibility>,
}

/// The visibility icons IntelliJ's structure views put after an element's
/// icon (`VisibilityIcons`; Kotlin's internal is the package-local one).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Visibility {
    Public,
    Protected,
    Package,
    Private,
}

/// The icon for a declaration of `access` rank (see [`access_level`]).
pub fn visibility(kotlin: bool, access: u8) -> Visibility {
    match (access, kotlin) {
        (1, _) => Visibility::Public,
        (4, _) => Visibility::Private,
        (2, true) | (3, false) => Visibility::Package,
        _ => Visibility::Protected,
    }
}

/// [`access_level`] of a member: a Java interface's members and enum
/// constants are public without a modifier.
pub fn member_access(kotlin: bool, line: &str, name: &str, implicitly_public: bool) -> u8 {
    match access_level(kotlin, line, name) {
        3 if !kotlin && implicitly_public => 1,
        access => access,
    }
}

/// The rows' order: each declaration followed by its members.
pub fn order(nodes: &[Node], by_visibility: bool, alphabetically: bool) -> Vec<usize> {
    let mut children: Vec<Vec<usize>> = vec![Vec::new(); nodes.len()];
    let mut roots = Vec::new();
    for (i, n) in nodes.iter().enumerate() {
        match n.parent.filter(|&p| p < i) {
            Some(p) => children[p].push(i),
            None => roots.push(i),
        }
    }
    let sort = |list: &mut Vec<usize>| {
        list.sort_by(|&a, &b| {
            let (a, b) = (&nodes[a], &nodes[b]);
            let access = if by_visibility { a.access.cmp(&b.access) } else { std::cmp::Ordering::Equal };
            access.then_with(|| if alphabetically { a.name.to_lowercase().cmp(&b.name.to_lowercase()) } else { std::cmp::Ordering::Equal })
        })
    };
    sort(&mut roots);
    for list in &mut children {
        sort(list);
    }
    let mut out = Vec::with_capacity(nodes.len());
    let mut stack: Vec<usize> = roots.into_iter().rev().collect();
    while let Some(i) = stack.pop() {
        out.push(i);
        stack.extend(children[i].iter().rev());
    }
    out
}

/// The visibility rank of the declaration of `name` on `line`, by the
/// modifiers before the name: Kotlin's public 1, internal 2, protected 3,
/// private 4 (public by default); Java's public 1, protected 2, package 3,
/// private 4.
pub fn access_level(kotlin: bool, line: &str, name: &str) -> u8 {
    let before = line.find(name).map_or(line, |at| &line[..at]);
    let has = |word: &str| before.split(|c: char| !c.is_alphanumeric()).any(|w| w == word);
    if has("private") {
        4
    } else if has("protected") {
        if kotlin { 3 } else { 2 }
    } else if kotlin && has("internal") {
        2
    } else if has("public") || kotlin {
        1
    } else {
        3
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(parent: Option<usize>, name: &str, access: u8) -> Node {
        Node { parent, name: name.to_owned(), access, inherited: false, visibility: None }
    }

    #[test]
    fn sorters_order_siblings_only() {
        // class B { private fun z(); fun a() }  fun c()  private val d
        let nodes = [node(None, "B", 1), node(Some(0), "z", 4), node(Some(0), "a", 1), node(None, "c", 1), node(None, "d", 4)];
        assert_eq!(order(&nodes, false, false), [0, 1, 2, 3, 4]);
        assert_eq!(order(&nodes, false, true), [0, 2, 1, 3, 4]);
        assert_eq!(order(&nodes, true, false), [0, 2, 1, 3, 4]);
        // Visibility first, then the name: B and c are public, d private.
        let nodes = [node(None, "d", 4), node(None, "c", 1), node(None, "B", 1)];
        assert_eq!(order(&nodes, true, true), [2, 1, 0]);
        assert_eq!(order(&nodes, true, false), [1, 2, 0]);
    }

    #[test]
    fn visibility_comes_from_the_modifiers() {
        assert_eq!(access_level(true, "    private fun load() {", "load"), 4);
        assert_eq!(access_level(true, "internal class Repo", "Repo"), 2);
        assert_eq!(access_level(true, "    protected open val x = 1", "x"), 3);
        assert_eq!(access_level(true, "fun privateHelper()", "privateHelper"), 1);
        assert_eq!(access_level(false, "    void run() {", "run"), 3);
        assert_eq!(access_level(false, "    protected void run() {", "run"), 2);
        assert_eq!(access_level(false, "public class A {", "A"), 1);
    }

    #[test]
    fn interface_members_are_public_and_icons_follow_the_language() {
        assert_eq!(member_access(false, "    void run();", "run", true), 1);
        assert_eq!(member_access(false, "    private void run() {", "run", true), 4);
        assert_eq!(member_access(false, "    void run() {", "run", false), 3);
        assert_eq!(visibility(true, 2), Visibility::Package);
        assert_eq!(visibility(true, 3), Visibility::Protected);
        assert_eq!(visibility(false, 2), Visibility::Protected);
        assert_eq!(visibility(false, 3), Visibility::Package);
        assert_eq!(visibility(false, 4), Visibility::Private);
    }
}
