---
id: android-live-templates
title: Android Studio 自带的 Android 实时模板（logd、Toast 等）
features: 编辑器
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/android-live-templates
pr: 831
claimed: 2026-12-28
files: src/domain/android_templates.rs, src/domain/live_templates.rs, vendor/gpui-base/src/input/editor, vendor/gpui-component/src/input/popovers/completion_menu.rs
---

## 要做什么

照 AS 的 `android-templates/resources/liveTemplates/`，补上 Kotlin 和 Java 的 Android 模板组（`logd` / `logt` / `toast` / `newInstance` / `starter` 等）。

## 进度

- 2026-12-28：完成。
  - `domain/android_templates.rs` 由 AS 的 XML 生成（`KOTLIN_GROUPS` / `JAVA_GROUPS`，61 个）；`live_templates::builtin_groups` 把它们接在 IntelliJ 模板之后；新增 `Context::Comment`、`Computed::{LogCall, LogTagFile, LogTagClass, Random}`。
  - 窗口验证时发现补全弹窗里 Tab 不起作用：`indent_inline` 没把 Tab 交给弹窗。现在 `CompletionMenu` 接 `IndentInline`，走 `insert_completion_over(…, true, …)`（替换光标后的单词）；模板变量会话里弹窗开着时 `template_tab` 让出 Tab。
  - 没做：wrapIt、没有 context 的模板；是否只在 Android 项目里启用。
