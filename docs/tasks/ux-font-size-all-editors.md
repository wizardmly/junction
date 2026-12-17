---
id: ux-font-size-all-editors
title: Increase / Decrease Font Size in All Editors（Alt+Shift+. / ,）照 IntelliJ
features: [M9]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-font-size-all-editors
pr:
claimed: 2026-12-17
files: [src/ui/file_editor/editing.rs, src/ui/file_editor.rs, src/ui/keymap.rs]
---

## 要做什么

IntelliJ / Android Studio 的 Increase / Decrease Font Size in All Editors（`EditorIncreaseFontSizeGlobal` / `EditorDecreaseFontSizeGlobal`，默认 keymap Alt+Shift+. / Alt+Shift+,，macOS ⌃⇧. / ⌃⇧,）在编辑器里把所有编辑器的字号加减 1（改的是全局配色方案的字号，也就是设置里的字号），字号在 8 到上限之间。Junction 没有这两个动作，只能去 Settings › Editor › Font 改。

照 IntelliJ 的 `ChangeEditorFontSizeAction`（`global = true`）：在编辑器里按快捷键时把 Settings 的编辑器字号加减 1 并保存，编辑器、diff、merge、终端一起变；超出 Junction 设置页允许的 8–32 时不变。

## 进度
