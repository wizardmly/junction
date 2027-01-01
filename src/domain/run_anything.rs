//! Run Anything (double Ctrl), as IntelliJ's: what a typed command runs,
//! the groups the popup lists for a pattern, and the recent commands.

use std::path::PathBuf;

use crate::domain::completion::match_score;

/// Commands kept, the oldest dropped first.
const HISTORY_LIMIT: usize = 30;
/// IntelliJ's `RunAnythingRecentGroup` shows ten, the other groups five,
/// before "load more…".
const RECENT_SHOWN: usize = 10;
const SHOWN: usize = 5;

/// Gradle's options worth completing after `gradle `.
const GRADLE_OPTIONS: &[&str] = &[
    "--build-cache", "--configuration-cache", "--continue", "--debug", "--dry-run", "--info", "--no-build-cache",
    "--no-configuration-cache", "--no-daemon", "--offline", "--parallel", "--profile", "--quiet",
    "--refresh-dependencies", "--rerun-tasks", "--scan", "--stacktrace", "--warning-mode",
];

/// A project another window opened, which `open <name>` opens again.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Project {
    pub name: String,
    pub path: PathBuf,
}

/// What the popup searches.
#[derive(Default)]
pub struct Sources {
    /// Commands run before, oldest first.
    pub history: Vec<String>,
    pub configurations: Vec<String>,
    pub projects: Vec<Project>,
    /// Task paths with their module (`:app:assembleDebug`), and `:app`-less
    /// names run in every module (`assembleDebug`).
    pub gradle_tasks: Vec<String>,
}

/// What a command does when run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    /// The run configuration of this name.
    Configuration(String),
    Project(PathBuf),
    /// `gradle …`: the tasks and arguments.
    Gradle(Vec<String>),
    /// Anything else: a program and its arguments, run in the project.
    Program(Vec<String>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Configuration,
    Project,
    Gradle,
    Program,
    /// A line of the `?` list: picking it types its prefix.
    Help,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    /// What picking the item puts in the field and runs.
    pub command: String,
    /// Gray text at the right: a recent project's path.
    pub description: String,
    pub kind: Kind,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Group {
    pub title: &'static str,
    pub items: Vec<Item>,
    /// Items shown before "load more…".
    pub shown: usize,
}

/// What `command` runs; none for an empty one.
pub fn target(command: &str, sources: &Sources) -> Option<Target> {
    let command = command.trim();
    if command.is_empty() {
        return None;
    }
    if sources.configurations.iter().any(|c| c == command) {
        return Some(Target::Configuration(command.to_owned()));
    }
    if let Some(project) = command.strip_prefix("open ").and_then(|name| sources.projects.iter().find(|p| p.name == name.trim())) {
        return Some(Target::Project(project.path.clone()));
    }
    let mut words = crate::domain::run::split_command_line(command);
    match words.first().map(String::as_str) {
        Some("gradle") if words.len() > 1 => {
            words.remove(0);
            Some(Target::Gradle(words))
        }
        Some(_) => Some(Target::Program(words)),
        None => None,
    }
}

fn kind(command: &str, sources: &Sources) -> Kind {
    match target(command, sources) {
        Some(Target::Configuration(_)) => Kind::Configuration,
        Some(Target::Project(_)) => Kind::Project,
        Some(Target::Gradle(_)) => Kind::Gradle,
        _ => Kind::Program,
    }
}

/// IntelliJ's `*pattern` matcher: anywhere in the text, or by camel humps.
fn matches(pattern: &str, text: &str) -> bool {
    // A hump match may start at any word: `asD` finds `:app:assembleDebug`.
    pattern.is_empty() || text.to_lowercase().contains(&pattern.to_lowercase()) || text.split([':', ' ']).any(|word| match_score(pattern, word).is_some())
}

/// The groups listed for `pattern`, those with nothing left out. `?…` lists
/// the commands there are.
pub fn groups(pattern: &str, sources: &Sources) -> Vec<Group> {
    if let Some(rest) = pattern.strip_prefix('?') {
        return help(rest.trim(), sources);
    }
    let item = |command: String, description: String, kind: Kind| Item { command, description, kind };
    let recent: Vec<Item> = sources
        .history
        .iter()
        .rev()
        .filter(|c| matches(pattern, c))
        .map(|c| item(c.clone(), String::new(), kind(c, sources)))
        .collect();
    let gradle = gradle_completions(pattern, &sources.gradle_tasks).into_iter().map(|c| item(c, String::new(), Kind::Gradle)).collect();
    let configurations = sources.configurations.iter().filter(|c| matches(pattern, c)).map(|c| item(c.clone(), String::new(), Kind::Configuration)).collect();
    let projects = sources
        .projects
        .iter()
        .map(|p| item(format!("open {}", p.name), p.path.display().to_string(), Kind::Project))
        .filter(|i| matches(pattern, &i.command))
        .collect();
    [
        Group { title: "Recent", items: recent, shown: RECENT_SHOWN },
        Group { title: "Gradle Tasks", items: gradle, shown: SHOWN },
        Group { title: "Run Configurations", items: configurations, shown: SHOWN },
        Group { title: "Recent projects", items: projects, shown: SHOWN },
    ]
    .into_iter()
    .filter(|g| !g.items.is_empty())
    .collect()
}

fn help(pattern: &str, sources: &Sources) -> Vec<Group> {
    let item = |command: &str, description: &str| Item { command: command.to_owned(), description: description.to_owned(), kind: Kind::Help };
    let mut groups = vec![Group { title: "Gradle", items: vec![item("gradle <taskName...> <--option-name...>", "")], shown: SHOWN }];
    if !sources.projects.is_empty() {
        groups.push(Group { title: "Recent projects", items: vec![item("open <project name>", "")], shown: SHOWN });
    }
    groups.push(Group { title: "Run Configurations", items: vec![item("<configuration name>", "")], shown: SHOWN });
    groups.push(Group { title: "Command line", items: vec![item("<program> <arguments...>", "Runs in the project directory")], shown: SHOWN });
    for group in &mut groups {
        group.items.retain(|i| matches(pattern, &i.command));
    }
    groups.retain(|g| !g.items.is_empty());
    groups
}

/// What the help line `command` types into the field.
pub fn help_prefix(command: &str) -> &str {
    command.split_once('<').map_or(command, |(prefix, _)| prefix)
}

/// The tasks `gradle ` completes: each synced task path, and each name once
/// (run in every module that has it).
pub fn task_choices(paths: Vec<String>) -> Vec<String> {
    let names: std::collections::BTreeSet<String> = paths.iter().filter_map(|p| p.rsplit(':').next()).map(str::to_owned).collect();
    paths.into_iter().chain(names).collect()
}

/// `RunAnythingCommandLineProvider.getValues`: while the pattern is `gradle
/// …` (or the start of `gradle `), the line completed with each task or
/// option that fits its last word.
pub fn gradle_completions(pattern: &str, tasks: &[String]) -> Vec<String> {
    let line = if let Some(line) = pattern.strip_prefix("gradle ") {
        line
    } else if !pattern.is_empty() && "gradle ".starts_with(pattern) {
        ""
    } else {
        return Vec::new();
    };
    let word = line.rsplit(char::is_whitespace).next().unwrap_or_default();
    let before = line[..line.len() - word.len()].trim();
    let used: Vec<&str> = before.split_whitespace().collect();
    let prefix = if before.is_empty() { "gradle".to_owned() } else { format!("gradle {before}") };
    let mut paths: Vec<&str> = tasks.iter().map(String::as_str).filter(|t| t.starts_with(':')).collect();
    let mut names: Vec<&str> = tasks.iter().map(String::as_str).filter(|t| !t.starts_with(':')).collect();
    paths.sort_unstable();
    names.sort_unstable();
    let options = GRADLE_OPTIONS.iter().copied();
    let ordered: Vec<&str> = if word.starts_with('-') {
        options.chain(names).chain(paths).collect()
    } else if word.starts_with(':') {
        paths.into_iter().chain(names).chain(options).collect()
    } else {
        names.into_iter().chain(paths).chain(options).collect()
    };
    let mut found: Vec<&str> = ordered.into_iter().filter(|v| !used.contains(v) && matches(word, v)).collect();
    // Those starting with the word first: `r` lists `run` before `jar`.
    let lower = word.to_lowercase();
    found.sort_by_key(|v| !v.to_lowercase().starts_with(&lower) && !v.rsplit(':').next().is_some_and(|n| n.to_lowercase().starts_with(&lower)));
    found.into_iter().map(|v| format!("{prefix} {v}")).collect()
}

/// Moves `command` to the end of the recent ones.
pub fn remember(history: &mut Vec<String>, command: &str) {
    history.retain(|c| c != command);
    history.push(command.to_owned());
    let excess = history.len().saturating_sub(HISTORY_LIMIT);
    history.drain(..excess);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sources() -> Sources {
        Sources {
            history: vec!["ls -la".into(), "gradle clean".into(), "app".into()],
            configurations: vec!["app".into(), "All Tests".into()],
            projects: vec![Project { name: "Jetchat".into(), path: "/p/Jetchat".into() }],
            gradle_tasks: vec![":app:assembleDebug".into(), "assembleDebug".into(), "clean".into(), ":app:lint".into()],
        }
    }

    #[test]
    fn a_command_runs_what_it_names() {
        let s = sources();
        assert_eq!(target("app", &s), Some(Target::Configuration("app".into())));
        assert_eq!(target("All Tests", &s), Some(Target::Configuration("All Tests".into())));
        assert_eq!(target("open Jetchat", &s), Some(Target::Project("/p/Jetchat".into())));
        assert_eq!(target("open nowhere", &s), Some(Target::Program(vec!["open".into(), "nowhere".into()])));
        assert_eq!(target(" gradle :app:lint --info ", &s), Some(Target::Gradle(vec![":app:lint".into(), "--info".into()])));
        assert_eq!(target("git log \"a b\"", &s), Some(Target::Program(vec!["git".into(), "log".into(), "a b".into()])));
        assert_eq!(target("  ", &s), None);
    }

    #[test]
    fn groups_as_intellij_orders_them() {
        let all = groups("", &sources());
        assert_eq!(all.iter().map(|g| g.title).collect::<Vec<_>>(), ["Recent", "Run Configurations", "Recent projects"]);
        // The newest first, each with the icon of what it runs.
        assert_eq!(all[0].items.iter().map(|i| (i.command.as_str(), i.kind)).collect::<Vec<_>>(), [("app", Kind::Configuration), ("gradle clean", Kind::Gradle), ("ls -la", Kind::Program)]);
        let typed = groups("jet", &sources());
        assert_eq!(typed.iter().map(|g| g.title).collect::<Vec<_>>(), ["Recent projects"]);
        assert_eq!(typed[0].items[0].description, "/p/Jetchat");
    }

    #[test]
    fn gradle_completes_the_last_word() {
        let tasks = sources().gradle_tasks;
        assert_eq!(gradle_completions("gr", &tasks)[..2], ["gradle assembleDebug", "gradle clean"]);
        assert_eq!(gradle_completions("gradle :a", &tasks)[..2], ["gradle :app:assembleDebug", "gradle :app:lint"]);
        assert_eq!(gradle_completions("gradle clean asD", &tasks), ["gradle clean assembleDebug", "gradle clean :app:assembleDebug"]);
        assert!(gradle_completions("gradle clean --off", &tasks).contains(&"gradle clean --offline".to_owned()));
        assert!(gradle_completions("gradle clean cle", &tasks).is_empty());
        assert_eq!(gradle_completions("gradle l", &tasks)[..2], ["gradle :app:lint", "gradle assembleDebug"]);
        assert!(gradle_completions("git", &tasks).is_empty());
        assert!(gradle_completions("", &tasks).is_empty());
    }

    #[test]
    fn tasks_by_path_and_by_name() {
        let paths = vec![":app:lint".to_owned(), ":lib:lint".to_owned()];
        assert_eq!(task_choices(paths), [":app:lint", ":lib:lint", "lint"]);
    }

    #[test]
    fn help_lists_the_commands() {
        let help = groups("?", &sources());
        assert_eq!(help[0].items[0].command, "gradle <taskName...> <--option-name...>");
        assert_eq!(help_prefix(&help[0].items[0].command), "gradle ");
        assert_eq!(help_prefix("open <project name>"), "open ");
        assert_eq!(groups("?open", &sources()).len(), 1);
    }

    #[test]
    fn remembers_the_last_commands() {
        let mut history: Vec<String> = (0..HISTORY_LIMIT).map(|i| format!("c{i}")).collect();
        remember(&mut history, "c5");
        assert_eq!(history.len(), HISTORY_LIMIT);
        assert_eq!(history.last().unwrap(), "c5");
        remember(&mut history, "new");
        assert_eq!(history.len(), HISTORY_LIMIT);
        assert_eq!(history[0], "c1");
    }
}
