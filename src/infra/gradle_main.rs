//! Running a module's `main` with Gradle, as IntelliJ delegates an
//! Application configuration: an init script adds a `JavaExec` task
//! (`ApplicationTaskInitScript.gradle`) on the source set's runtime
//! classpath.

use std::path::PathBuf;

use crate::domain::run::ApplicationTarget;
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
    format!(
        r#"// Written by Junction for running a main class.
allprojects {{ p ->
    p.afterEvaluate {{
        if (p.path == {module} && p.extensions.findByName('sourceSets') != null) {{
            p.tasks.register({task}, JavaExec) {{ t ->
                t.group = 'other'
                t.classpath = p.sourceSets[{source_set}].runtimeClasspath
                t.mainClass.set({class})
                t.workingDir = p.rootDir
                t.jvmArgs({vm_options})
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
        vm_options = list(vm_options),
        arguments = list(arguments),
    )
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
        assert_eq!(target.task_path(":app"), ":app:a.Outer$Inner.main()");
        assert_eq!(target.task_path(":"), ":a.Outer$Inner.main()");
    }
}
