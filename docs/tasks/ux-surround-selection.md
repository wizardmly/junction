---
id: ux-surround-selection
title: 选中文字后输入引号或括号就把它包起来
features: 基本编辑操作；设置（Smart Keys 页）
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-surround-selection
pr:
claimed: 2026-12-11
files:
  - vendor/gpui-base/src/input/base/state.rs
  - src/settings.rs
  - src/ui/settings_dialog.rs
  - src/ui/file_editor.rs
---

## 要做什么

AS 里选中一段文字再输入 `(` 或 `"`，会把选区包成 `(…)` / `"…"`（Smart Keys 的 “Surround selection on typing quote or brace”，默认开）。Junction 会把选区替换成这个字符。照 IntelliJ 的 `SelectionQuotingTypedHandler.beforeSelectionRemoved` 实现，并在 Smart Keys 页加开关。

## 进度

