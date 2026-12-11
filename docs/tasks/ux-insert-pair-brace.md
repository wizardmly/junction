---
id: ux-insert-pair-brace
title: Enter 时补 '}'（Smart Keys › Insert pair '}'）
features: docs/FEATURES.md 第 9 节 Smart Keys 页、第 49 节
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-insert-pair-brace
pr:
claimed: 2026-12-11
files: vendor/gpui-base/src/input/base/state.rs, src/settings.rs, src/ui/settings_dialog.rs, src/ui/file_editor.rs, docs/FEATURES.md
---

## 要做什么

照 IntelliJ 的 `EnterAfterUnmatchedBraceHandler`（Kotlin 的 `KotlinEnterAfterUnmatchedBraceHandler`）：光标紧跟在没配对的 `{` 后面按 Enter 时，在下一行补上 `}`，光标留在中间缩进好的空行（这行后面原有的文字移进块里）。Smart Keys 页的 Enter 组加 “Insert pair '}'”，默认开。

## 进度
