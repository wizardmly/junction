---
id: ux-paste-plain-text
title: Paste as Plain Text（Ctrl+Alt+Shift+V），粘贴时不调缩进、不加 import
features: [M9]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-paste-plain-text
pr:
claimed: 2026-12-17
files: [vendor/gpui-base/src/input/base/state.rs, src/ui/editing.rs, src/ui/file_editor.rs, src/ui/keymap.rs, src/ui/workspace/menu.rs]
---

## 要做什么

IntelliJ 的 `EditorPasteSimple`（Paste as Plain Text，$default 键 Ctrl+Alt+Shift+V，在 Edit › Copy / Paste Special 和编辑器右键的 Copy / Paste Special 里）：`SimplePasteAction` 走 `BasePasteHandler` → `EditorCopyPasteHelper.pasteTransferable`，照常处理多光标和整行粘贴，但不跑 `CopyPastePostProcessor`，所以不调缩进、不加 import。Junction 现在只有 Ctrl+V，Java / Kotlin 里多行粘贴一定按 Reformat on paste 调整，没有办法原样粘贴。

## 进度
