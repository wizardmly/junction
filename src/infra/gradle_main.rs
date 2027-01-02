//! Running a module's `main` with Gradle, as IntelliJ delegates an
//! Application configuration: an init script adds a `JavaExec` task
//! (`ApplicationTaskInitScript.gradle`) on the source set's runtime
//! classpath.

use std::path::PathBuf;

use crate::domain::run::{parse_env, ApplicationTarget};
use crate::index::libraries::cache_dir;

/// A Groovy string literal.
fn literal(text: &str) -> String {
    format!("'{}'", text.replace('\\', "\\\\").replace('\'', "\\'").replace('\n', "\\n").replace('\r', "\\r"))
}

fn list(words: &[String]) -> String {
    format!("[{}]", words.iter().map(|w| literal(w)).collect::<Vec<_>>().join(", "))
}

/// The init script adding `target`'s task to the project at `module`, with
/// its arguments already split into words; with `debug_port`, the JVM
/// waits there for the debugger.
pub fn application_script(module: &str, target: &ApplicationTarget, vm_options: &[String], arguments: &[String], debug_port: Option<u16>) -> String {
    let debug = debug_port.map(|port| format!("t.jvmArgs('-agentlib:jdwp=transport=dt_socket,server=y,suspend=y,address=127.0.0.1:{port}')")).unwrap_or_default();
    let source_set = if target.source_set.is_empty() { "main" } else { &target.source_set };
    let environment: String = parse_env(&target.environment).iter().map(|(name, value)| format!("t.environment({}, {})\n                ", literal(name), literal(value))).collect();
    format!(
        r#"// Written by Junction for running a main class.
allprojects {{ p ->
    p.afterEvaluate {{
        if (p.path == {module} && p.extensions.findByName('sourceSets') != null) {{
            p.tasks.register({task}, JavaExec) {{ t ->
                t.group = 'other'
                t.classpath = p.sourceSets[{source_set}].runtimeClasspath
                t.mainClass.set({class})
                t.workingDir = {working_directory}
                {environment}t.jvmArgs({vm_options})
                t.args({arguments})
                {debug}
            }}
        }}
    }}
}}
"#,
        module = literal(module),
        task = literal(&target.task_name()),
        source_set = literal(source_set),
        class = literal(&target.main_class),
        working_directory = working_directory(&target.working_directory),
        vm_options = list(vm_options),
        arguments = list(arguments),
    )
}

/// Where the program runs: the project's directory unless the
/// configuration names one, which may use IntelliJ's path macros and be
/// relative to it.
fn working_directory(directory: &str) -> String {
    let directory = directory.trim();
    if directory.is_empty() {
        return "p.rootDir".to_owned();
    }
    for (macro_name, base) in [("$PROJECT_DIR$", "p.rootDir"), ("$MODULE_WORKING_DIR$", "p.projectDir"), ("$MODULE_DIR$", "p.projectDir")] {
        if let Some(rest) = directory.strip_prefix(macro_name) {
            return format!("new File({base}, {})", literal(rest.trim_start_matches(['/', '\\'])));
        }
    }
    format!("p.rootProject.file({})", literal(directory))
}

/// The script in Junction's cache, named by its content so that two runs
/// at once don't share a file.
pub fn write(script: &str) -> std::io::Result<PathBuf> {
    use std::hash::{Hash as _, Hasher as _};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    script.hash(&mut hasher);
    let dir = cache_dir().ok_or_else(|| std::io::Error::other("no cache directory"))?.join("gradle-run");
    std::fs::create_dir_all(&dir)?;
    let path = dir.join(format!("main-{:016x}.gradle", hasher.finish()));
    std::fs::write(&path, script)?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_task_and_its_values() {
        let target = ApplicationTarget { main_class: "a.Outer$Inner".into(), ..Default::default() };
        let script = application_script(":app", &target, &["-Dname=it's".into()], &["a b".into(), "c\\d".into()], None);
        assert!(script.contains("p.path == ':app'"));
        assert!(script.contains("register('a.Outer$Inner.main()', JavaExec)"));
        assert!(script.contains("p.sourceSets['main'].runtimeClasspath"));
        assert!(script.contains(r"t.jvmArgs(['-Dname=it\'s'])"));
        assert!(script.contains(r"t.args(['a b', 'c\\d'])"));
        assert!(!script.contains("jdwp"));
        assert!(application_script(":", &target, &[], &[], Some(5005)).contains("address=127.0.0.1:5005"));
        assert!(script.contains("t.workingDir = p.rootDir") && !script.contains("t.environment("));
        let target = ApplicationTarget { working_directory: "$PROJECT_DIR$/run".into(), environment: "NAME=it's;N=1".into(), ..target };
        let script = application_script(":app", &target, &[], &[], None);
        assert!(script.contains("t.workingDir = new File(p.rootDir, 'run')"));
        assert!(script.contains("t.environment('NAME', 'it\\'s')") && script.contains("t.environment('N', '1')"));
        let relative = ApplicationTarget { working_directory: "data".into(), ..target.clone() };
        assert!(application_script(":app", &relative, &[], &[], None).contains("t.workingDir = p.rootProject.file('data')"));
        assert_eq!(target.task_path(":app"), ":app:a.Outer$Inner.main()");
        assert_eq!(target.task_path(":"), ":a.Outer$Inner.main()");
    }
}
