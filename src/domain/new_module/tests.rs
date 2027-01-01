use super::*;

const CATALOG: &str = "[versions]\nandroidGradlePlugin = \"9.1.0\"\nkotlin = \"2.3.0\"\nminSdk = \"26\"\ncompileSdk = \"36\"\ncoreKtx = \"1.16.0\"\n\n[libraries]\nandroidx-core-ktx = { module = \"androidx.core:core-ktx\", version.ref = \"coreKtx\" }\n\n[plugins]\nandroid-application = { id = \"com.android.application\", version.ref = \"androidGradlePlugin\" }\ncompose = { id = \"org.jetbrains.kotlin.plugin.compose\", version.ref = \"kotlin\" }\n";
const ROOT: &str = "// Top\nplugins {\n    alias(libs.plugins.android.application) apply false\n    alias(libs.plugins.compose) apply false\n}\n";
const APP: &str = "plugins {\n    alias(libs.plugins.android.application)\n    alias(libs.plugins.compose)\n}\n\nandroid {\n    compileSdk = libs.versions.compileSdk.get().toInt()\n    compileSdkMinor = 2\n    defaultConfig {\n        minSdk = libs.versions.minSdk.get().toInt()\n    }\n}\n";

fn project() -> Project {
    Project {
        settings: ("settings.gradle.kts".into(), "rootProject.name = \"Demo\"\ninclude(\":app\")\n".into()),
        root_build: Some(("build.gradle.kts".into(), ROOT.into())),
        catalog: Some(CATALOG.into()),
        app_build: Some(APP.into()),
    }
}

fn module(kind: ModuleKind, name: &str, min_sdk: u32) -> NewModule {
    NewModule { kind, name: name.into(), package: default_package(name), class_name: "MyClass".into(), min_sdk }
}

fn text<'a>(files: &'a [ProjectFile], path: &str) -> &'a str {
    &files.iter().find(|f| f.path == path).unwrap_or_else(|| panic!("no {path}: {:?}", files.iter().map(|f| &f.path).collect::<Vec<_>>())).text
}

#[test]
fn names_and_includes() {
    assert_eq!(module_dir(":core:data"), "core/data");
    assert_eq!(gradle_path("core:data"), ":core:data");
    assert_eq!(default_package(":core:data"), "com.example.data");
    assert_eq!(name_error("mylibrary"), None);
    assert!(name_error(":").is_some());
    assert!(name_error("a::b").is_some());
    assert!(name_error("my lib").is_some());
    assert!(name_error("..").is_some());
    let settings = "include(\":app\")\ninclude ':core:data', ':ui'\ninclude(\n    \":sync\",\n)\n// include(\":old\")\nrootProject.name = \"lib\"\n";
    for name in ["app", ":core:data", "ui", "sync"] {
        assert!(included(settings, name), "{name}");
    }
    assert!(!included(settings, "old"));
    assert!(!included(settings, "lib"));
    assert!(!included(settings, "core"));
    assert!(error(&module(ModuleKind::AndroidLibrary, "app", 24), settings).is_some_and(|e| e.contains("already exists")));
    let mut library = module(ModuleKind::Library, "lib2", 24);
    library.class_name = "1Bad".into();
    assert!(error(&library, settings).is_some_and(|e| e.contains("class name")));
}

#[test]
fn reads_the_apps_sdks() {
    assert_eq!(app_min_sdk(&project()), 26);
    assert_eq!(sdk_value(APP, "compileSdk").as_deref(), Some("libs.versions.compileSdk.get().toInt()"));
    assert_eq!(sdk_value("    compileSdkVersion 33\n", "compileSdk").as_deref(), Some("33"));
    assert_eq!(sdk_value("    minSdk(21) // low\n", "minSdk").as_deref(), Some("21"));
    assert_eq!(sdk_value("    compileSdk {\n        version = release(36) {\n            minorApiLevel = 1\n        }\n    }\n", "compileSdk").as_deref(), Some("36"));
    assert_eq!(sdk_value("    compileSdkMinor = 2\n", "compileSdk"), None);
}

#[test]
fn adds_an_android_library() {
    let files = files(&module(ModuleKind::AndroidLibrary, ":mylibrary", 26), &project());
    let build = text(&files, "mylibrary/build.gradle.kts");
    assert!(build.starts_with("plugins {\n    alias(libs.plugins.android.library)\n}\n"), "{build}");
    assert!(build.contains("namespace = \"com.example.mylibrary\""));
    assert!(build.contains("compileSdk = libs.versions.compileSdk.get().toInt()\n"));
    assert!(build.contains("minSdk = libs.versions.minSdk.get().toInt()\n"));
    assert!(build.contains("    implementation(libs.androidx.core.ktx)\n    implementation(libs.androidx.appcompat)\n"), "{build}");
    // AGP's built-in Kotlin: no Kotlin block.
    assert!(!build.contains("kotlin {"));
    assert_eq!(text(&files, "settings.gradle.kts"), "rootProject.name = \"Demo\"\ninclude(\":app\")\ninclude(\":mylibrary\")\n");
    assert!(text(&files, "build.gradle.kts").contains("    alias(libs.plugins.compose) apply false\n    alias(libs.plugins.android.library) apply false\n}\n"));
    let catalog = text(&files, CATALOG_PATH);
    assert!(catalog.contains("android-library = { id = \"com.android.library\", version.ref = \"androidGradlePlugin\" }"), "{catalog}");
    assert!(catalog.contains("androidx-appcompat = { group = \"androidx.appcompat\", name = \"appcompat\", version.ref = \"appcompat\" }"));
    assert!(catalog.contains("androidx-junit = { group = \"androidx.test.ext\", name = \"junit\""));
    // The entry it had is used, not added again.
    assert_eq!(catalog.matches("androidx.core").count(), 1);
    assert!(text(&files, "mylibrary/src/androidTest/java/com/example/mylibrary/ExampleInstrumentedTest.kt").contains("\"com.example.mylibrary.test\""));
    assert_eq!(text(&files, "mylibrary/consumer-rules.pro"), "");

    // Another minimum SDK is written as its number.
    let files = super::files(&module(ModuleKind::AndroidLibrary, "other", 30), &project());
    assert!(text(&files, "other/build.gradle.kts").contains("minSdk = 30\n"));
}

#[test]
fn follows_kotlin_android_and_ids() {
    let project = Project {
        settings: ("settings.gradle".into(), "include ':app'\n".into()),
        root_build: Some(("build.gradle".into(), "plugins {\n    id 'com.android.application' version '8.7.0' apply false\n    id 'org.jetbrains.kotlin.android' version '2.0.0' apply false\n}\n".into())),
        catalog: None,
        app_build: Some("plugins {\n    id 'com.android.application'\n    id 'org.jetbrains.kotlin.android'\n}\nandroid {\n    compileSdk 35\n    defaultConfig {\n        minSdk 23\n    }\n}\n".into()),
    };
    assert_eq!(app_min_sdk(&project), 23);
    let files = files(&module(ModuleKind::AndroidLibrary, "core:data", 23), &project);
    let build = text(&files, "core/data/build.gradle.kts");
    assert!(build.starts_with("plugins {\n    id(\"com.android.library\")\n    id 'org.jetbrains.kotlin.android'\n}\n") || build.starts_with("plugins {\n    id(\"com.android.library\")\n    id(\"org.jetbrains.kotlin.android\")\n}\n"), "{build}");
    assert!(build.contains("compileSdk = 35\n") && build.contains("minSdk = 23\n"));
    assert!(build.contains("jvmTarget = org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_11"));
    assert!(build.contains("testImplementation(\"junit:junit:4.13.2\")"));
    assert!(text(&files, "build.gradle").contains("    id 'com.android.library' version '8.7.0' apply false\n}\n"));
    assert_eq!(text(&files, "settings.gradle"), "include ':app'\ninclude ':core:data'\n");
}

#[test]
fn adds_a_kotlin_library() {
    let module = module(ModuleKind::Library, "lib", 24);
    let files = files(&module, &project());
    let build = text(&files, "lib/build.gradle.kts");
    assert!(build.starts_with("plugins {\n    id(\"java-library\")\n    alias(libs.plugins.kotlin.jvm)\n}\n"), "{build}");
    assert_eq!(text(&files, "lib/src/main/java/com/example/lib/MyClass.kt"), "package com.example.lib\n\nclass MyClass {\n}\n");
    assert!(text(&files, CATALOG_PATH).contains("kotlin-jvm = { id = \"org.jetbrains.kotlin.jvm\", version.ref = \"kotlin\" }"));
    assert!(text(&files, "build.gradle.kts").contains("alias(libs.plugins.kotlin.jvm) apply false"));
    assert_eq!(first_file(&module), "lib/src/main/java/com/example/lib/MyClass.kt");
    assert!(!files.iter().any(|f| f.path.ends_with("AndroidManifest.xml")));
}

#[test]
fn leaves_classpath_plugins_to_the_classpath() {
    let project = Project {
        settings: ("settings.gradle".into(), "include ':app'\n".into()),
        root_build: Some(("build.gradle".into(), "buildscript {\n    dependencies {\n        classpath 'com.android.tools.build:gradle:8.1.0'\n    }\n}\n".into())),
        catalog: None,
        app_build: None,
    };
    let files = files(&module(ModuleKind::AndroidLibrary, "x", 24), &project);
    assert!(text(&files, "x/build.gradle.kts").starts_with("plugins {\n    id(\"com.android.library\")\n}\n"));
    assert!(!files.iter().any(|f| f.path == "build.gradle"));
}
