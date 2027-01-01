use super::*;

fn project(template: Template) -> NewProject {
    NewProject { template, name: "My Application".into(), package: "com.example.myapplication".into(), location: PathBuf::from(if cfg!(windows) { "C:\\p\\MyApplication" } else { "/p/MyApplication" }), min_sdk: 24 }
}

fn text<'a>(files: &'a [ProjectFile], path: &str) -> &'a str {
    &files.iter().find(|f| f.path == path).unwrap_or_else(|| panic!("no {path}")).text
}

#[test]
fn names_follow_the_project_name() {
    assert_eq!(folder_name("My Application"), "MyApplication");
    assert_eq!(identifier("my cool-app"), "MyCoolApp");
    assert_eq!(identifier("2048"), "App2048");
    assert_eq!(identifier("我的应用"), "App");
    assert_eq!(default_package("My Application"), "com.example.myapplication");
    assert_eq!(default_package("New"), "com.example.newapp");
}

#[test]
fn rejects_bad_names_and_packages() {
    assert!(name_error("  ").is_some());
    assert!(name_error("a/b").is_some());
    assert!(name_error("My \"App\"").is_some());
    assert!(name_error("Tom's App").is_none());
    assert!(package_error("com.example.app_2").is_none());
    for bad in ["", "app", "com..app", "com.2app", "com.example.my-app", "com.example.new", "com._x"] {
        assert!(package_error(bad).is_some(), "{bad}");
    }
    assert!(error(&project(Template::EmptyActivity)).is_none());
    assert!(error(&NewProject { location: "relative".into(), ..project(Template::EmptyActivity) }).is_some());
}

#[test]
fn empty_activity_is_a_compose_app() {
    let files = files(&project(Template::EmptyActivity));
    let activity = text(&files, "app/src/main/java/com/example/myapplication/MainActivity.kt");
    assert!(activity.starts_with("package com.example.myapplication\n"));
    assert!(activity.contains("MyApplicationTheme {"));
    assert!(text(&files, "app/src/main/java/com/example/myapplication/ui/theme/Theme.kt").contains("fun MyApplicationTheme("));
    let build = text(&files, "app/build.gradle.kts");
    assert!(build.contains("minSdk = 24") && build.contains("compose = true") && build.contains("alias(libs.plugins.kotlin.compose)"));
    assert!(text(&files, "settings.gradle.kts").contains("rootProject.name = \"My Application\""));
    assert!(text(&files, "app/src/main/AndroidManifest.xml").contains("android:name=\".MainActivity\""));
    assert_eq!(first_file(&project(Template::EmptyActivity)).as_deref(), Some("app/src/main/java/com/example/myapplication/MainActivity.kt"));
}

#[test]
fn no_activity_has_no_compose() {
    let files = files(&project(Template::NoActivity));
    assert!(!files.iter().any(|f| f.path.ends_with("MainActivity.kt")));
    let build = text(&files, "app/build.gradle.kts");
    assert!(!build.contains("compose") && build.contains("libs.material"));
    assert!(!text(&files, "app/src/main/AndroidManifest.xml").contains("<activity"));
    assert!(first_file(&project(Template::NoActivity)).is_none());
}

/// Every `libs.…` a build file names is in the catalog, and no mark is left.
#[test]
fn catalog_holds_what_the_builds_use() {
    for template in Template::ALL {
        let files = files(&project(template));
        let catalog = text(&files, "gradle/libs.versions.toml");
        let names: Vec<String> = catalog.lines().filter_map(|l| l.split_once(" = {").map(|(n, _)| n.replace('-', "."))).collect();
        for path in ["build.gradle.kts", "app/build.gradle.kts"] {
            for part in text(&files, path).split("libs.").skip(1) {
                let used: String = part.chars().take_while(|c| c.is_alphanumeric() || *c == '.').collect();
                let used = used.strip_prefix("plugins.").unwrap_or(&used);
                assert!(names.iter().any(|n| n == used), "{used} in {path}");
            }
        }
        for file in &files {
            assert!(!file.text.contains("__"), "unfilled mark in {}", file.path);
        }
    }
}

#[test]
fn the_name_is_escaped_where_it_goes() {
    let files = files(&NewProject { name: "Tom's $x & Co".into(), ..project(Template::EmptyActivity) });
    assert!(text(&files, "app/src/main/res/values/strings.xml").contains(">Tom\\'s $x &amp; Co<"));
    assert!(text(&files, "settings.gradle.kts").contains("rootProject.name = \"Tom's \\$x & Co\""));
}

#[test]
fn local_properties_reads_back() {
    let text = local_properties(Path::new("C:\\Users\\me\\Android\\Sdk"));
    assert_eq!(crate::domain::project_structure::sdk_dir(&text).as_deref(), Some("C:\\Users\\me\\Android\\Sdk"));
}
