---
id: ux-quick-doc-keyboard
title: 体验：Ctrl+Q（macOS F1）在光标处打开 Quick Documentation
features: "16. 代码导航 / Quick Documentation"
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-quick-doc-keyboard
pr:
claimed: 2026-12-04
files:
  - src/ui/file_editor/quick_doc.rs
  - src/ui/file_editor.rs
  - vendor/gpui-base/src/input/editor/lsp/hover.rs
  - vendor/gpui-base/src/input/editor/mod.rs
  - vendor/gpui-base/src/input/base/kind.rs
  - vendor/gpui-base/src/input/base/state.rs
  - vendor/gpui-component/src/input/popovers/hover_popover.rs
---

## 要做什么

Quick Documentation 只能靠鼠标悬停打开，Ctrl+Q 没反应。IntelliJ 里 Ctrl+Q（macOS F1）在光标处的符号上立刻弹出文档，鼠标移动不会关掉它，Esc、点别处或移动光标才关。

## 进度

- 2026-12-04：claim。
