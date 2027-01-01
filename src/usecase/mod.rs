//! Use cases: one per IDE feature, driving the domain through its ports.
//! They know nothing about GPUI or how a port is implemented.

pub mod merged_manifest;
pub mod mark_directory;
pub mod create_module;
pub mod create_project;
pub mod override_file_type;
pub mod inspect_code;
pub mod analyze_apk;
pub mod manage_sdk;
pub mod inspect_layout;
pub mod profile_app;
pub mod inspect_database;
pub mod inspect_background_tasks;
pub mod inspect_network;
pub mod android_resources;
pub mod resource_folding;
pub mod import_class;
pub mod clean_up_files;
pub mod translations;
pub mod check_syntax;
pub mod complete_doc;
pub mod compile_on_save;
pub mod debug_session;
pub mod hot_swap;
pub mod evaluate;
pub mod dependency_updates;
pub mod local_history;
pub mod logcat;
pub mod run_app;
pub mod rename_symbol;
pub mod update_calls;
pub mod project_edits;
pub mod run_tests;
pub mod complete_code;
pub mod sync_project;
pub mod project_structure;
