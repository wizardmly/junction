---
id: ux-tab-out-of-pairs
title: 自动补上的右括号 / 引号前按 Tab 跳出去
features: 基本编辑操作；设置（Smart Keys 页）
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-tab-out-of-pairs
pr:
claimed: 2026-12-11
files:
  - vendor/gpui-base/src/input/base/state.rs
  - vendor/gpui-base/src/input/editor/auto_close.rs
  - vendor/gpui-base/src/input/editor/indent.rs
  - src/settings.rs
  - src/ui/settings_dialog.rs
  - src/ui/file_editor.rs
---

## 要做什么

AS 里输入 `foo("bar` 时编辑器补上 `")`，光标停在 `bar` 后面，这时按 Tab 会跳过补上的 `"`，再按跳过 `)`（Smart Keys 的 “Jump outside closing bracket/quote with Tab when typing”，默认开）。Junction 按 Tab 会插入缩进。照 IntelliJ 的 `BraceOrQuoteOutAction` / `TabOutScopesTracker` 实现，并在 Smart Keys 页加开关。

## 进度

