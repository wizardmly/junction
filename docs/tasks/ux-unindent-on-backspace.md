---
id: ux-unindent-on-backspace
title: 缩进里按 Backspace 一次退到该在的位置（Unindent on Backspace）
features: 基本编辑操作；设置（Smart Keys 页）
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-unindent-on-backspace
pr:
claimed: 2026-12-11
files:
  - vendor/gpui-base/src/input/base/state.rs
  - vendor/gpui-component/src/input/mod.rs
  - src/settings.rs
  - src/ui/settings_dialog.rs
  - src/ui/file_editor.rs
---

## 要做什么

AS 里光标在一行的缩进里按 Backspace，会一次退到这一行该在的缩进位置；已经在那里时直接接到上一行末尾（比如回车后后悔了，空行上按一下就回去）。这是 Smart Keys 的 “Unindent on Backspace:”，默认 To proper indent position。Junction 一次只删一个空格。照 IntelliJ 的 `SmartIndentingBackspaceHandler` / `SimpleIndentingBackspaceHandler` 实现，Smart Keys 页加下拉。

## 进度

