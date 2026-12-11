---
id: ux-smart-end-blank-line
title: 空行按 End 把光标放到缩进位置（Smart Keys › End on blank line moves caret to indent position）
features: docs/FEATURES.md 第 9 节 Smart Keys 页、第 49 节
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-smart-end-blank-line
pr:
claimed: 2026-12-11
files: vendor/gpui-base/src/input/base/state.rs, vendor/gpui-base/src/input/base/movement.rs, src/settings.rs, src/ui/settings_dialog.rs, src/ui/file_editor.rs, docs/FEATURES.md
---

## 要做什么

照 IntelliJ 的 `EndHandler`（`CodeInsightSettings.SMART_END_ACTION`，默认开）：光标所在行只有空白时按 End，把这行的空白换成这一行该有的缩进，光标放到缩进末尾。Smart Keys 页加 “End on blank line moves caret to indent position”。

## 进度
