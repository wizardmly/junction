---
id: ux-font-size-all-editors
title: Increase / Decrease Font Size in All Editors（Alt+Shift+. / ,）照 IntelliJ
features: [M9]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-font-size-all-editors
pr: 639
claimed: 2026-12-17
files: [src/ui/file_editor/editing.rs, src/ui/file_editor.rs, src/ui/keymap.rs]
---

## 要做什么

IntelliJ / Android Studio 的 Increase / Decrease Font Size in All Editors（`EditorIncreaseFontSizeGlobal` / `EditorDecreaseFontSizeGlobal`，默认 keymap Alt+Shift+. / Alt+Shift+,，macOS ⌃⇧. / ⌃⇧,）在编辑器里把所有编辑器的字号加减 1（改的是全局配色方案的字号，也就是设置里的字号），字号在 8 到上限之间。Junction 没有这两个动作，只能去 Settings › Editor › Font 改。

照 IntelliJ 的 `ChangeEditorFontSizeAction`（`global = true`）：在编辑器里按快捷键时把 Settings 的编辑器字号加减 1 并保存，编辑器、diff、merge、终端一起变；超出 Junction 设置页允许的 8–32 时不变。

## 进度

- 2026-12-17：做完。
  - `src/ui/file_editor/editing.rs`：`editing::IncreaseFontSizeGlobal` / `DecreaseFontSizeGlobal`，代码里绑 `alt-shift-.` / `alt-shift-,`（macOS `ctrl-shift-.` / `ctrl-shift-,`），Linux 上 Shift 加符号键报成 `alt->` / `alt-<`，由 keymap 的 `shifted_symbol_alias` 补上。`step_editor_font` 用 `stepped_font_tenths`（以 0.1 点为单位加减 10，超出 80–320 返回 `None`）算新字号，`Settings::update` 保存并刷新。测试 `steps_the_font_a_point_within_settings_range`。
  - `src/ui/file_editor.rs` 注册两个 handler；`src/ui/keymap.rs` 加两个条目（`EditorIncreaseFontSizeGlobal` / `EditorDecreaseFontSizeGlobal`）。
  - 没做：只改当前编辑器的 Increase / Decrease Font Size（`EditorIncreaseFontSize`，IntelliJ 没有默认键，要每个编辑器单独记字号）、Reset Font Size / Reset Font Size in All Editors。
  - 测过：`cargo test` 1097 通过，release 构建 11 个警告（和 master 一样），Linux Xvfb 实测（settings.conf 里的 `editor_font_size` 12.5 → 15.5 → 12.5）。macOS 键没有真机验证。
