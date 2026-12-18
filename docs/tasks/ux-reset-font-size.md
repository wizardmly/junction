---
id: ux-reset-font-size
title: Reset Font Size in All Editors
features: [M9]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-reset-font-size
pr:
claimed: 2026-12-18
files: [src/settings.rs, src/ui/settings_dialog.rs, src/ui/file_editor/editing.rs, src/ui/keymap.rs]
---

## 要做什么

照 IntelliJ 的 `EditorResetFontSizeGlobal`（`ResetFontSizeActionBase.AllEditorsStrategy`）：Increase / Decrease Font Size in All Editors（Alt+Shift+. / ,）
调过字号之后，Reset Font Size in All Editors 把字号恢复到调之前的大小。没有默认快捷键，Keymap 页和 Find Action 里有。

## 进度
