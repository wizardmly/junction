//! Keymaps as IntelliJ's `KeymapImpl` / `DefaultKeymap` / `KeymapSchemeManager`
//! define them: the bundled keymaps (IntelliJ's own XML files, in
//! `assets/keymaps`), each inheriting from a parent, and the user's copies of
//! them, which override some actions' shortcuts.
//!
//! Shortcuts are in GPUI's syntax (`ctrl-shift-n`, a second stroke after a
//! space); actions are named by IntelliJ's action ids (`GotoClass`).

use std::collections::{BTreeMap, HashMap};

/// The operating system a keymap list is for (IntelliJ shows only the
/// bundled keymaps of the current one, `DefaultKeymap.isBundledKeymapHidden`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Os {
    Windows,
    MacOs,
    Linux,
}

/// The Linux desktop, which picks the default keymap there.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Desktop {
    Gnome,
    Kde,
    Other,
}

/// A keymap IntelliJ bundles.
pub struct Bundled {
    /// IntelliJ's keymap name (`$default`, `Mac OS X 10.5+`…), which the
    /// XML's `parent` attributes use.
    pub id: &'static str,
    xml: &'static str,
}

macro_rules! bundled {
    ($id:expr, $file:expr) => {
        Bundled { id: $id, xml: include_str!(concat!("../../assets/keymaps/", $file)) }
    };
}

pub const DEFAULT: &str = "$default";
pub const MAC_OS: &str = "Mac OS X 10.5+";
pub const MAC_OS_CLASSIC: &str = "Mac OS X";
pub const XWIN: &str = "Default for XWin";
pub const GNOME: &str = "Default for GNOME";
pub const KDE: &str = "Default for KDE";

pub static BUNDLED: &[Bundled] = &[
    bundled!(DEFAULT, "default.xml"),
    bundled!(XWIN, "xwin.xml"),
    bundled!(GNOME, "gnome.xml"),
    bundled!(KDE, "kde.xml"),
    bundled!(MAC_OS, "macos.xml"),
    bundled!(MAC_OS_CLASSIC, "mac-classic.xml"),
    bundled!("macOS System Shortcuts", "macos-system.xml"),
    bundled!("Eclipse", "eclipse.xml"),
    bundled!("Eclipse (Mac OS X)", "eclipse-mac.xml"),
    bundled!("Emacs", "emacs.xml"),
    bundled!("NetBeans 6.5", "netbeans.xml"),
    bundled!("Sublime Text", "sublime.xml"),
    bundled!("Sublime Text (Mac OS X)", "sublime-mac.xml"),
    bundled!("Visual Studio", "visual-studio.xml"),
];

fn is_linux_keymap(id: &str) -> bool {
    matches!(id, XWIN | GNOME | KDE)
}

fn is_mac_keymap(id: &str) -> bool {
    matches!(id, MAC_OS | MAC_OS_CLASSIC | "macOS System Shortcuts" | "Eclipse (Mac OS X)" | "Sublime Text (Mac OS X)")
}

/// `DefaultKeymap.isBundledKeymapHidden`: Linux keymaps only on Linux,
/// macOS ones only on macOS.
pub fn is_shown(id: &str, os: Os) -> bool {
    !((os != Os::Linux && is_linux_keymap(id)) || (os != Os::MacOs && is_mac_keymap(id)))
}

/// `DefaultKeymap.defaultKeymapName`.
pub fn default_keymap(os: Os, desktop: Desktop) -> &'static str {
    match (os, desktop) {
        (Os::MacOs, _) => MAC_OS,
        (Os::Linux, Desktop::Gnome) => GNOME,
        (Os::Linux, Desktop::Kde) => KDE,
        (Os::Linux, Desktop::Other) => XWIN,
        (Os::Windows, _) => DEFAULT,
    }
}

/// `XDG_CURRENT_DESKTOP` (`ubuntu:GNOME`, `KDE`…) as IntelliJ's `UnixDesktopEnv`.
pub fn desktop_from(xdg_current_desktop: &str) -> Desktop {
    let parts: Vec<String> = xdg_current_desktop.split(':').map(|p| p.trim().to_ascii_uppercase()).collect();
    if parts.iter().any(|p| p == "GNOME") {
        Desktop::Gnome
    } else if parts.iter().any(|p| p == "KDE") {
        Desktop::Kde
    } else {
        Desktop::Other
    }
}

/// `DefaultKeymap.getKeymapPresentableName`.
pub fn presentable_name(id: &str, os: Os) -> String {
    match id {
        MAC_OS => "macOS".into(),
        DEFAULT => "Windows".into(),
        GNOME => "GNOME".into(),
        KDE => "KDE".into(),
        XWIN => "XWin".into(),
        MAC_OS_CLASSIC => format!("IntelliJ IDEA Classic{}", if os == Os::MacOs { "" } else { " (macOS)" }),
        "NetBeans 6.5" => "NetBeans".into(),
        _ => match id.strip_suffix(" (Mac OS X)").or_else(|| id.strip_suffix(" OSX")) {
            Some(base) => format!("{base} (macOS)"),
            None => id.to_owned(),
        },
    }
}

/// Whether GPUI reports the numpad's `* + - / .` by name (`multiply`, …):
/// it does on Linux and FreeBSD, and gives the character elsewhere.
const NUMPAD_NAMES: bool = cfg!(any(target_os = "linux", target_os = "freebsd"));

/// Whether a Shift + symbol or digit binding needs [`shifted_symbol_alias`]:
/// on the platforms whose keys GPUI reads through xkb.
pub const SHIFTED_SYMBOL_ALIASES: bool = NUMPAD_NAMES;

/// GPUI on Linux reports Shift with a symbol or digit key as the character
/// it types, without Shift (Ctrl+Shift+- arrives as `ctrl-_`, Ctrl+Shift+1
/// as `ctrl-!`), and the keymap binds keys without a keyboard mapper, so a
/// `ctrl-shift--` binding never matched there. The same shortcut as it
/// arrives on a US layout, or `None` when no stroke has Shift on such a key.
pub fn shifted_symbol_alias(keys: &str) -> Option<String> {
    let mut changed = false;
    let strokes: Vec<String> = keys
        .split(' ')
        .map(|stroke| {
            let (mods, key) = match stroke.strip_suffix("--") {
                Some(mods) => (mods, "-"),
                None => match stroke.rsplit_once('-') {
                    Some((mods, key)) if !key.is_empty() => (mods, key),
                    _ => ("", stroke),
                },
            };
            let mods: Vec<&str> = mods.split('-').filter(|m| !m.is_empty()).collect();
            let shifted = mods.contains(&"shift").then(|| us_shifted(key)).flatten();
            match shifted {
                Some(shifted) => {
                    changed = true;
                    mods.iter().filter(|m| **m != "shift").map(|m| format!("{m}-")).collect::<String>() + shifted
                }
                None => stroke.to_owned(),
            }
        })
        .collect();
    changed.then(|| strokes.join(" "))
}

/// What Shift makes of a key on a US layout.
fn us_shifted(key: &str) -> Option<&'static str> {
    Some(match key {
        "`" => "~",
        "1" => "!",
        "2" => "@",
        "3" => "#",
        "4" => "$",
        "5" => "%",
        "6" => "^",
        "7" => "&",
        "8" => "*",
        "9" => "(",
        "0" => ")",
        "-" => "_",
        "=" => "+",
        "[" => "{",
        "]" => "}",
        "\\" => "|",
        ";" => ":",
        "'" => "\"",
        "," => "<",
        "." => ">",
        "/" => "?",
        _ => return None,
    })
}

/// An IntelliJ keystroke (`control shift N`, `meta OPEN_BRACKET`) in GPUI's
/// syntax (`ctrl-shift-n`, `cmd-[`); `None` for keys GPUI has no name for.
pub fn keystroke_from_intellij(stroke: &str) -> Option<String> {
    let mut modifiers: Vec<&str> = Vec::new();
    let mut key = None;
    for token in stroke.split_whitespace() {
        match token.to_ascii_lowercase().as_str() {
            "control" | "ctrl" => modifiers.push("ctrl"),
            "alt" => modifiers.push("alt"),
            "shift" => modifiers.push("shift"),
            "meta" => modifiers.push("cmd"),
            "altgraph" | "pressed" | "typed" | "released" => return None,
            _ => key = Some(token.to_ascii_uppercase()),
        }
    }
    let key = key?;
    // GPUI's order (`Keystroke::unparse`): ctrl, alt, cmd, shift.
    modifiers.sort_by_key(|m| ["ctrl", "alt", "cmd", "shift"].iter().position(|x| x == m));
    let name = match key.as_str() {
        k if k.len() == 1 && k.chars().all(|c| c.is_ascii_alphanumeric()) => k.to_ascii_lowercase(),
        k if k.starts_with('F') && k[1..].parse::<u8>().is_ok_and(|n| (1..=24).contains(&n)) => k.to_ascii_lowercase(),
        k if k.starts_with("NUMPAD") && k.len() == 7 => k[6..].to_owned(),
        "LEFT" | "KP_LEFT" => "left".into(),
        "RIGHT" | "KP_RIGHT" => "right".into(),
        "UP" | "KP_UP" => "up".into(),
        "DOWN" | "KP_DOWN" => "down".into(),
        "HOME" => "home".into(),
        "END" => "end".into(),
        "PAGE_UP" => "pageup".into(),
        "PAGE_DOWN" => "pagedown".into(),
        "INSERT" => "insert".into(),
        "DELETE" => "delete".into(),
        "BACK_SPACE" => "backspace".into(),
        "ENTER" => "enter".into(),
        "TAB" => "tab".into(),
        "ESCAPE" => "escape".into(),
        "SPACE" => "space".into(),
        "COMMA" => ",".into(),
        // GPUI on Linux names the numpad operators after their keysyms
        // (`kp_multiply` → `multiply`) and keeps Shift on them, so
        // `control shift MULTIPLY` only matches as `ctrl-shift-multiply`:
        // as `ctrl-shift-*` it never matched, and Ctrl+Shift+NumPad *
        // fell through to the `ctrl-*` of Expand to Level.
        "MULTIPLY" | "ADD" | "SUBTRACT" | "DIVIDE" | "DECIMAL" if NUMPAD_NAMES => key.to_ascii_lowercase(),
        "PERIOD" | "DECIMAL" => ".".into(),
        "SLASH" | "DIVIDE" => "/".into(),
        "BACK_SLASH" => "\\".into(),
        "SEMICOLON" => ";".into(),
        "QUOTE" => "'".into(),
        "BACK_QUOTE" => "`".into(),
        "OPEN_BRACKET" => "[".into(),
        "CLOSE_BRACKET" => "]".into(),
        "MINUS" | "SUBTRACT" => "-".into(),
        "EQUALS" => "=".into(),
        "PLUS" | "ADD" => "+".into(),
        "MULTIPLY" => "*".into(),
        _ => return None,
    };
    modifiers.dedup();
    modifiers.push(&name);
    Some(modifiers.join("-"))
}

/// `MacOSDefaultKeymap.mapModifiers`: Ctrl and Meta swapped.
fn swap_ctrl_cmd(shortcut: &str) -> String {
    shortcut
        .split(' ')
        .map(|stroke| {
            let parts: Vec<&str> = stroke.split('-').collect();
            // (A trailing "-" is the minus key: "ctrl--".)
            let (mods, key) = if stroke.ends_with("--") { (&parts[..parts.len() - 2], "-") } else { (&parts[..parts.len() - 1], parts[parts.len() - 1]) };
            let mut mods: Vec<&str> = mods
                .iter()
                .map(|m| match *m {
                    "ctrl" => "cmd",
                    "cmd" => "ctrl",
                    other => other,
                })
                .collect();
            mods.sort_by_key(|m| ["ctrl", "alt", "cmd", "shift"].iter().position(|x| x == m));
            let mut out = mods.join("-");
            if !out.is_empty() {
                out.push('-');
            }
            out + key
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// One keymap file: its parent and its own actions' shortcuts (an action
/// listed with no shortcut clears its parent's).
#[derive(Default, Debug)]
pub struct KeymapFile {
    pub parent: Option<String>,
    pub actions: HashMap<String, Vec<String>>,
}

pub fn parse_keymap(xml: &str) -> Result<KeymapFile, String> {
    let doc = roxmltree::Document::parse(xml).map_err(|e| e.to_string())?;
    let root = doc.root_element();
    let mut file = KeymapFile { parent: root.attribute("parent").map(str::to_owned), actions: HashMap::new() };
    for action in root.children().filter(|n| n.has_tag_name("action")) {
        let Some(id) = action.attribute("id") else { continue };
        let shortcuts = action
            .children()
            .filter(|n| n.has_tag_name("keyboard-shortcut"))
            .filter_map(|n| {
                let first = keystroke_from_intellij(n.attribute("first-keystroke")?)?;
                match n.attribute("second-keystroke") {
                    Some(second) => Some(format!("{first} {}", keystroke_from_intellij(second)?)),
                    None => Some(first),
                }
            })
            .collect();
        file.actions.insert(id.to_owned(), shortcuts);
    }
    Ok(file)
}

/// Android Studio's ApplyChangesAction and CodeSwapAction choose keys by
/// host OS, independently of the currently selected IntelliJ keymap.
pub fn apply_changes_shortcuts(os: Os) -> (&'static str, &'static str) {
    match os {
        Os::MacOs => ("ctrl-cmd-e", "ctrl-cmd-shift-e"),
        Os::Windows | Os::Linux => ("ctrl-f10", "ctrl-alt-f10"),
    }
}

/// The bundled keymaps, parsed once.
pub struct BundledKeymaps {
    files: HashMap<&'static str, KeymapFile>,
}

impl BundledKeymaps {
    pub fn load() -> Self {
        let mut files: HashMap<_, _> = BUNDLED.iter().filter_map(|b| Some((b.id, parse_keymap(b.xml).ok()?))).collect();
        // Plugin descriptors contribute to $default before keymap inheritance.
        // See project-system-gradle-plugin.xml, VcsActions.xml and
        // intellij.platform.vcs.dvcs.impl.xml in Android Studio 2026.2.2.
        if let Some(default) = files.get_mut(DEFAULT) {
            for (id, key) in [
                ("Android.SyncProject", "ctrl-shift-o"),
                ("CheckinProject", "ctrl-k"),
                ("Vcs.UpdateProject", "ctrl-t"),
                ("Vcs.Push", "ctrl-shift-k"),
                ("ChangesView.AddUnversioned", "ctrl-alt-a"),
                ("ChangesView.ShelveSilently", "ctrl-shift-h"),
                ("ChangesView.UnshelveSilently", "ctrl-alt-u"),
                ("Vcs.Log.GoToParent", "right"),
                ("Vcs.Log.GoToChild", "left"),
                ("RecentChanges", "alt-shift-c"),
                ("Git.Branches", "ctrl-shift-`"),
            ] {
                default.actions.entry(id.to_owned()).or_insert_with(|| vec![key.to_owned()]);
            }
        }
        // macOS switches windows with it (intellij.vcs.git.backend.xml).
        for mac in [MAC_OS_CLASSIC, MAC_OS] {
            if let Some(mac) = files.get_mut(mac) {
                mac.actions.entry("Git.Branches".to_owned()).or_default();
            }
        }
        Self { files }
    }

    /// Keep Go to File and Optimize Imports usable when a preset already
    /// owns the translated Gradle sync key (macOS and Eclipse respectively).
    pub fn gradle_sync_shortcuts(&self, keymap: &str) -> Vec<String> {
        let mut keys = self.shortcuts(keymap, "Android.SyncProject");
        for action in ["GotoFile", "OptimizeImports"] {
            let occupied = self.shortcuts(keymap, action);
            keys.retain(|key| !occupied.contains(key));
        }
        keys
    }

    pub fn contains(&self, id: &str) -> bool {
        self.files.contains_key(id)
    }

    /// `KeymapImpl.getShortcutList`: the keymap's own shortcuts for the
    /// action, else its parent's (converted by `Mac OS X*` keymaps).
    pub fn shortcuts(&self, keymap: &str, action: &str) -> Vec<String> {
        let Some(file) = self.files.get(keymap) else { return Vec::new() };
        if let Some(own) = file.actions.get(action) {
            return own.clone();
        }
        let Some(parent) = file.parent.as_deref() else { return Vec::new() };
        let inherited = self.shortcuts(parent, action);
        if keymap.starts_with(MAC_OS_CLASSIC) {
            inherited.iter().map(|s| swap_ctrl_cmd(s)).collect()
        } else {
            inherited
        }
    }
}

/// A keymap the user made: a copy of another keymap (bundled or theirs)
/// with some actions' shortcuts changed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UserKeymap {
    pub name: String,
    pub parent: String,
    /// Action → its shortcuts (empty: none).
    pub overrides: BTreeMap<String, Vec<String>>,
}

/// The keymaps and which one is active (IntelliJ's `KeymapManager`).
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct KeymapSettings {
    /// The active keymap: a bundled id or a user keymap's name; empty for the
    /// OS default.
    pub active: String,
    pub user: Vec<UserKeymap>,
    /// Action id → abbreviations in insertion order, shared by all keymaps.
    abbreviations: BTreeMap<String, Vec<String>>,
}

impl KeymapSettings {
    pub fn abbreviations(&self, action: &str) -> &[String] {
        self.abbreviations.get(action).map_or(&[], Vec::as_slice)
    }

    pub fn add_abbreviation(&mut self, action: &str, text: &str) -> bool {
        let text = text.trim();
        if action.is_empty() || text.is_empty() || text.contains(['\r', '\n']) {
            return false;
        }
        let names = self.abbreviations.entry(action.to_owned()).or_default();
        if !names.iter().any(|name| name == text) {
            names.push(text.to_owned());
        }
        true
    }

    pub fn remove_abbreviation(&mut self, action: &str, text: &str) {
        if let Some(names) = self.abbreviations.get_mut(action) {
            names.retain(|name| name != text);
            if names.is_empty() {
                self.abbreviations.remove(action);
            }
        }
    }

    /// IntelliJ's AbbreviationManager.findActions uses the exact query.
    pub fn abbreviated_actions<'a>(&'a self, query: &'a str) -> impl Iterator<Item = &'a str> {
        self.abbreviations.iter().filter_map(move |(action, names)| names.iter().any(|name| name == query).then_some(action.as_str()))
    }

    pub fn user(&self, name: &str) -> Option<&UserKeymap> {
        self.user.iter().find(|k| k.name == name)
    }

    pub fn user_mut(&mut self, name: &str) -> Option<&mut UserKeymap> {
        self.user.iter_mut().find(|k| k.name == name)
    }

    /// The action's shortcuts in `keymap`; `None` when no keymap in its
    /// chain says (the caller falls back to the built-in shortcut).
    #[cfg(test)]
    pub fn shortcuts(&self, bundled: &BundledKeymaps, keymap: &str, action: &str) -> Option<Vec<String>> {
        let mut name = keymap;
        for _ in 0..32 {
            match self.user(name) {
                Some(user) => {
                    if let Some(keys) = user.overrides.get(action) {
                        return Some(keys.clone());
                    }
                    name = &user.parent;
                }
                None => {
                    return bundled.contains(name).then(|| bundled.shortcuts(name, action));
                }
            }
        }
        None
    }

    /// The shortcuts a user keymap in `keymap`'s chain gives the action.
    pub fn user_override(&self, keymap: &str, action: &str) -> Option<Vec<String>> {
        let mut name = keymap;
        for _ in 0..32 {
            let user = self.user(name)?;
            if let Some(keys) = user.overrides.get(action) {
                return Some(keys.clone());
            }
            name = &user.parent;
        }
        None
    }

    /// The bundled keymap at the root of `keymap`'s chain.
    pub fn root<'a>(&'a self, keymap: &'a str) -> &'a str {
        let mut name = keymap;
        for _ in 0..32 {
            match self.user(name) {
                Some(user) => name = &user.parent,
                None => break,
            }
        }
        name
    }

    /// `KeymapSchemeManager.getMutableKeymap`'s name for a copy:
    /// "Windows copy", then "Windows copy 1", …
    pub fn copy_name(&self, of: &str) -> String {
        let mut name = format!("{of} copy");
        let mut i = 1;
        while self.user(&name).is_some() {
            name = format!("{of} copy {i}");
            i += 1;
        }
        name
    }

    /// Duplicate: a new user keymap on `parent`, as IntelliJ's copy (its
    /// shortcuts are the parent's until changed).
    pub fn duplicate(&mut self, parent: &str, name: String) {
        self.user.push(UserKeymap { name, parent: parent.to_owned(), overrides: BTreeMap::new() });
    }

    /// Rename a user keymap; its children follow.
    pub fn rename(&mut self, from: &str, to: &str) {
        for keymap in &mut self.user {
            if keymap.name == from {
                keymap.name = to.to_owned();
            }
            if keymap.parent == from {
                keymap.parent = to.to_owned();
            }
        }
        if self.active == from {
            self.active = to.to_owned();
        }
    }

    /// Delete a user keymap: its children take its parent and its changes.
    pub fn delete(&mut self, name: &str) {
        let Some(ix) = self.user.iter().position(|k| k.name == name) else { return };
        let removed = self.user.remove(ix);
        for keymap in &mut self.user {
            if keymap.parent == name {
                keymap.parent = removed.parent.clone();
                for (action, keys) in &removed.overrides {
                    keymap.overrides.entry(action.clone()).or_insert_with(|| keys.clone());
                }
            }
        }
        if self.active == name {
            self.active = removed.parent;
        }
    }

    /// The text of `keymaps.conf`:
    /// Global active keymap and one line per abbreviation, followed by
    /// the user keymap blocks. Abbreviations can include both | and =.
    pub fn serialize(&self) -> String {
        let mut out = format!("active={}\n", self.active);
        for (action, names) in &self.abbreviations {
            for name in names {
                out.push_str(&format!("abbreviation.{action}={name}\n"));
            }
        }
        for keymap in &self.user {
            out.push_str(&format!("\n[{}]\nparent={}\n", keymap.name, keymap.parent));
            for (action, keys) in &keymap.overrides {
                out.push_str(&format!("{action}={}\n", keys.join("|")));
            }
        }
        out
    }

    pub fn parse(text: &str) -> Self {
        let mut settings = Self::default();
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
                settings.user.push(UserKeymap { name: name.to_owned(), parent: DEFAULT.to_owned(), overrides: BTreeMap::new() });
                continue;
            }
            let Some((key, value)) = line.split_once('=') else { continue };
            let (key, value) = (key.trim(), value.trim());
            match settings.user.last_mut() {
                None if key == "active" => settings.active = value.to_owned(),
                None if key.starts_with("abbreviation.") => {
                    settings.add_abbreviation(&key["abbreviation.".len()..], value);
                }
                None => {}
                Some(keymap) if key == "parent" => keymap.parent = value.to_owned(),
                Some(keymap) => {
                    keymap.overrides.insert(key.to_owned(), value.split('|').map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned).collect());
                }
            }
        }
        settings
    }
}

/// The keymap list as IntelliJ's combo box orders it (`keymapComparator`):
/// the default keymap first, then by name; a user keymap right after the
/// keymap it was copied from.
pub fn ordered(names: &[(String, Option<String>)], default: &str, display: impl Fn(&str) -> String) -> Vec<String> {
    // (name, parent): parent None for bundled keymaps.
    fn key<'a>(name: &'a str, names: &'a [(String, Option<String>)]) -> Vec<&'a str> {
        let mut chain = vec![name];
        let mut current = name;
        for _ in 0..32 {
            match names.iter().find(|(n, _)| n == current).and_then(|(_, p)| p.as_deref()) {
                Some(parent) => {
                    chain.push(parent);
                    current = parent;
                }
                None => break,
            }
        }
        chain.reverse();
        chain
    }
    let mut list: Vec<(Vec<&str>, &str)> = names.iter().map(|(n, _)| (key(n, names), n.as_str())).collect();
    list.sort_by(|(a, _), (b, _)| {
        for (x, y) in a.iter().zip(b.iter()) {
            if x != y {
                return match (*x == default, *y == default) {
                    (true, _) => std::cmp::Ordering::Less,
                    (_, true) => std::cmp::Ordering::Greater,
                    _ => display(x).to_lowercase().cmp(&display(y).to_lowercase()),
                };
            }
        }
        a.len().cmp(&b.len())
    });
    list.into_iter().map(|(_, n)| n.to_owned()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_intellij_keystrokes() {
        assert_eq!(keystroke_from_intellij("control shift N").as_deref(), Some("ctrl-shift-n"));
        assert_eq!(keystroke_from_intellij("meta OPEN_BRACKET").as_deref(), Some("cmd-["));
        assert_eq!(keystroke_from_intellij("shift control alt MINUS").as_deref(), Some("ctrl-alt-shift--"));
        assert_eq!(keystroke_from_intellij("alt F12").as_deref(), Some("alt-f12"));
        assert_eq!(keystroke_from_intellij("control k").as_deref(), Some("ctrl-k"));
        assert_eq!(keystroke_from_intellij("BACK_SPACE").as_deref(), Some("backspace"));
        assert_eq!(keystroke_from_intellij("control CONTEXT_MENU"), None);
        assert_eq!(shifted_symbol_alias("ctrl-shift--").as_deref(), Some("ctrl-_"));
        assert_eq!(shifted_symbol_alias("ctrl-alt-shift-/").as_deref(), Some("ctrl-alt-?"));
        assert_eq!(shifted_symbol_alias("ctrl-shift-1").as_deref(), Some("ctrl-!"));
        assert_eq!(shifted_symbol_alias("ctrl-k shift-=").as_deref(), Some("ctrl-k +"));
        assert_eq!(shifted_symbol_alias("ctrl-shift-n"), None);
        assert_eq!(shifted_symbol_alias("ctrl--"), None);
        assert_eq!(shifted_symbol_alias("ctrl-shift-multiply 1"), None);
        let star = if NUMPAD_NAMES { "ctrl-shift-multiply" } else { "ctrl-shift-*" };
        assert_eq!(keystroke_from_intellij("control shift MULTIPLY").as_deref(), Some(star));
        assert_eq!(keystroke_from_intellij("control MINUS").as_deref(), Some("ctrl--"));
        assert_eq!(swap_ctrl_cmd("ctrl-shift-n"), "cmd-shift-n");
        assert_eq!(swap_ctrl_cmd("ctrl-alt-cmd-x"), "ctrl-alt-cmd-x");
        assert_eq!(swap_ctrl_cmd("ctrl-- cmd-k"), "cmd-- ctrl-k");
    }

    #[test]
    fn resolves_the_bundled_keymaps_as_intellij() {
        let b = BundledKeymaps::load();
        assert_eq!(b.files.len(), BUNDLED.len(), "every bundled keymap parses");
        // Windows ($default).
        assert_eq!(b.shortcuts(DEFAULT, "GotoClass"), ["ctrl-n"]);
        assert_eq!(b.shortcuts(DEFAULT, "GotoFile"), ["ctrl-shift-n"]);
        assert_eq!(b.shortcuts(DEFAULT, "FindInPath"), ["ctrl-shift-f"]);
        // macOS: its own, and $default's converted.
        assert_eq!(b.shortcuts(MAC_OS, "GotoClass"), ["cmd-o"]);
        assert_eq!(b.shortcuts(MAC_OS, "Generate"), ["cmd-n", "ctrl-enter"]);
        assert_eq!(b.shortcuts(MAC_OS, "FindInPath"), ["cmd-shift-f"]);
        assert_eq!(b.shortcuts(MAC_OS, "GotoAction"), ["cmd-shift-a"]);
        // Linux: XWin moves Show Usages off Ctrl+Alt+F7; GNOME inherits it.
        assert_eq!(b.shortcuts(XWIN, "ShowUsages"), ["ctrl-alt-7"]);
        assert_eq!(b.shortcuts(GNOME, "ShowUsages"), ["ctrl-alt-7"]);
        assert_eq!(b.shortcuts(GNOME, "Back"), ["alt-shift-left"]);
        // A macOS child keymap inherits macOS's shortcuts unconverted.
        assert_eq!(b.shortcuts("Sublime Text (Mac OS X)", "FindInPath"), ["cmd-shift-f"]);
        assert!(b.shortcuts("Eclipse", "GotoClass").contains(&"ctrl-shift-t".to_owned()));
        // Basic editing: $default's Copy/Redo, macOS's own caret keys, Emacs's.
        assert_eq!(b.shortcuts(DEFAULT, "$Copy"), ["ctrl-c", "ctrl-insert"]);
        assert_eq!(b.shortcuts(DEFAULT, "$Redo"), ["ctrl-shift-z", "alt-shift-backspace"]);
        assert_eq!(b.shortcuts(MAC_OS, "$Copy"), ["cmd-c", "cmd-insert"]);
        assert_eq!(b.shortcuts(MAC_OS, "EditorLineStart"), ["cmd-left", "ctrl-a", "home"]);
        assert_eq!(b.shortcuts(MAC_OS, "$Undo"), ["cmd-z"]);
        assert!(b.shortcuts("Emacs", "EditorLeft").contains(&"ctrl-b".to_owned()));
    }

    #[test]
    fn android_studio_plugin_defaults_follow_the_os_or_the_selected_keymap() {
        let b = BundledKeymaps::load();
        for os in [Os::Windows, Os::Linux, Os::MacOs] {
            let keys = apply_changes_shortcuts(os);
            if os == Os::MacOs {
                assert_eq!(keys, ("ctrl-cmd-e", "ctrl-cmd-shift-e"));
            } else {
                assert_eq!(keys, ("ctrl-f10", "ctrl-alt-f10"));
            }
            for preset in BUNDLED.iter().filter(|p| is_shown(p.id, os)) {
                // AS removed its old Logcat reassignment. Problems owns 6.
                let digit = if is_mac_keymap(preset.id) { "cmd-6" } else { "alt-6" };
                assert!(b.shortcuts(preset.id, "ActivateProblemsViewToolWindow").iter().any(|k| k == digit), "{}", preset.id);
                for action in ["ActivateLogcatToolWindow", "ActivateDeviceManagerToolWindow"] {
                    assert!(b.shortcuts(preset.id, action).is_empty(), "{}", preset.id);
                }
            }
        }
        for name in [DEFAULT, XWIN, GNOME, KDE] {
            assert_eq!(b.gradle_sync_shortcuts(name), ["ctrl-shift-o"]);
        }
        assert_eq!(b.gradle_sync_shortcuts(MAC_OS_CLASSIC), ["cmd-shift-o"]);
        for name in [MAC_OS, "macOS System Shortcuts", "Eclipse", "Eclipse (Mac OS X)"] {
            assert!(b.gradle_sync_shortcuts(name).is_empty(), "{name}");
        }
    }

    #[test]
    fn vcs_plugin_shortcuts_inherit_and_respect_preset_replacements() {
        let b = BundledKeymaps::load();
        for (id, win, mac) in [
            ("CheckinProject", "ctrl-k", "cmd-k"),
            ("Vcs.Push", "ctrl-shift-k", "cmd-shift-k"),
            ("Vcs.UpdateProject", "ctrl-t", "cmd-t"),
            ("ChangesView.AddUnversioned", "ctrl-alt-a", "alt-cmd-a"),
            ("ChangesView.ShelveSilently", "ctrl-shift-h", "cmd-shift-h"),
        ] {
            assert_eq!(b.shortcuts(DEFAULT, id), [win], "{id}");
            assert_eq!(b.shortcuts(GNOME, id), [win], "{id}");
            assert_eq!(b.shortcuts(MAC_OS, id), [mac], "{id}");
        }
        assert_eq!(b.shortcuts(GNOME, "RecentChanges"), ["alt-shift-c"]);
        assert_eq!(b.shortcuts(XWIN, "Git.Branches"), ["ctrl-shift-`"]);
        assert!(b.shortcuts(MAC_OS, "Git.Branches").is_empty());
        assert_eq!(b.shortcuts("Visual Studio", "Vcs.ShowMessageHistory"), ["ctrl-h"]);
        assert!(b.shortcuts("Emacs", "Vcs.ShowMessageHistory").is_empty());
        assert!(b.shortcuts("Eclipse", "ChangesView.Move").is_empty());
        assert_eq!(b.shortcuts("Eclipse (Mac OS X)", "EditSource"), ["f3"]);
    }

    #[test]
    fn lists_keymaps_per_os_as_android_studio() {
        let shown = |os| BUNDLED.iter().filter(|b| is_shown(b.id, os)).map(|b| presentable_name(b.id, os)).collect::<Vec<_>>();
        let windows: Vec<(String, Option<String>)> = BUNDLED.iter().filter(|b| is_shown(b.id, Os::Windows)).map(|b| (b.id.to_owned(), None)).collect();
        let order = ordered(&windows, DEFAULT, |id| presentable_name(id, Os::Windows)).iter().map(|id| presentable_name(id, Os::Windows)).collect::<Vec<_>>();
        assert_eq!(order, ["Windows", "Eclipse", "Emacs", "NetBeans", "Sublime Text", "Visual Studio"]);
        assert!(shown(Os::MacOs).contains(&"macOS".to_owned()) && shown(Os::MacOs).contains(&"Eclipse (macOS)".to_owned()));
        assert!(shown(Os::Linux).contains(&"GNOME".to_owned()) && !shown(Os::Linux).contains(&"macOS".to_owned()));
        let linux: Vec<(String, Option<String>)> = BUNDLED.iter().filter(|b| is_shown(b.id, Os::Linux)).map(|b| (b.id.to_owned(), None)).collect();
        let order = ordered(&linux, XWIN, |id| presentable_name(id, Os::Linux)).iter().map(|id| presentable_name(id, Os::Linux)).collect::<Vec<_>>();
        assert_eq!(order, ["XWin", "Eclipse", "Emacs", "GNOME", "KDE", "NetBeans", "Sublime Text", "Visual Studio", "Windows"]);
        assert_eq!(default_keymap(Os::Linux, desktop_from("ubuntu:GNOME")), GNOME);
        assert_eq!(default_keymap(Os::Linux, desktop_from("i3")), XWIN);
    }

    #[test]
    fn abbreviations_are_global_and_match_exactly() {
        let mut s = KeymapSettings::parse("active=Default\n[Mine]\nparent=Default\nReformatCode=ctrl-alt-l\n");
        let before = s.clone();
        assert!(!s.add_abbreviation("ReformatCode", " "));
        assert!(!s.add_abbreviation("ReformatCode", "x\n[Fake]"));
        assert!(s.add_abbreviation("ReformatCode", " fmt "));
        s.add_abbreviation("ReformatCode", "fmt");
        s.add_abbreviation("ReformatCode", "整理|=");
        s.add_abbreviation("ShowSettings", "fmt");
        assert_eq!(s.abbreviations("ReformatCode"), ["fmt", "整理|="]);
        assert_eq!(s.abbreviated_actions("fmt").collect::<Vec<_>>(), ["ReformatCode", "ShowSettings"]);
        assert_eq!(s.abbreviated_actions("fm").count(), 0);
        assert_eq!(s.abbreviated_actions("FMT").count(), 0);
        assert_eq!(KeymapSettings::parse(&s.serialize()), s);
        s.remove_abbreviation("ReformatCode", "fmt");
        assert_eq!(s.abbreviated_actions("fmt").collect::<Vec<_>>(), ["ShowSettings"]);
        s.remove_abbreviation("ShowSettings", "fmt");
        s.remove_abbreviation("ReformatCode", "整理|=");
        assert_eq!(s, before);
    }

    #[test]
    fn user_keymaps_override_rename_delete_and_round_trip() {
        let b = BundledKeymaps::load();
        let mut s = KeymapSettings::default();
        let name = s.copy_name("Windows");
        assert_eq!(name, "Windows copy");
        s.duplicate(DEFAULT, name.clone());
        assert_eq!(s.copy_name("Windows"), "Windows copy 1");
        s.user_mut(&name).unwrap().overrides.insert("GotoClass".into(), vec!["ctrl-alt-n".into()]);
        s.active = name.clone();
        assert_eq!(s.shortcuts(&b, &name, "GotoClass"), Some(vec!["ctrl-alt-n".into()]));
        assert_eq!(s.shortcuts(&b, &name, "GotoFile"), Some(vec!["ctrl-shift-n".into()]));
        assert_eq!(s.shortcuts(&b, "nope", "GotoFile"), None);
        assert_eq!(s.user_override(&name, "GotoClass"), Some(vec!["ctrl-alt-n".into()]));
        assert_eq!((s.user_override(&name, "GotoFile"), s.root(&name)), (None, DEFAULT));
        assert_eq!(KeymapSettings::parse(&s.serialize()), s);
        s.duplicate(&name, "Mine".into());
        s.rename(&name, "Work");
        assert_eq!((s.active.as_str(), s.user("Mine").unwrap().parent.as_str()), ("Work", "Work"));
        s.delete("Work");
        assert_eq!(s.active, DEFAULT);
        assert_eq!(s.shortcuts(&b, "Mine", "GotoClass"), Some(vec!["ctrl-alt-n".into()]), "a child keeps its parent's changes");
        let order = ordered(&[("Mine".into(), Some(DEFAULT.into())), ("Emacs".into(), None), (DEFAULT.into(), None)], DEFAULT, |id| presentable_name(id, Os::Linux));
        assert_eq!(order, [DEFAULT, "Mine", "Emacs"]);
    }
}
