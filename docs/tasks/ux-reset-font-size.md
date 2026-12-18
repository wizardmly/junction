---
id: ux-reset-font-size
title: Reset Font Size in All Editors
features: [M9]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-reset-font-size
pr: 650
claimed: 2026-12-18
files: [src/settings.rs, src/ui/settings_dialog.rs, src/ui/file_editor.rs, src/ui/file_editor/editing.rs, src/ui/file_editor/sticky_lines.rs, src/ui/file_editor/context_info.rs, src/ui/file_editor/quick_definition.rs, src/ui/find_popup.rs, src/ui/find_view.rs, src/ui/search_everywhere.rs, src/ui/keymap.rs]
---

## 要做什么

照 IntelliJ 的 `EditorResetFontSizeGlobal`（`ResetFontSizeActionBase.AllEditorsStrategy`）：Increase / Decrease Font Size in All Editors（Alt+Shift+. / ,）
调过字号之后，Reset Font Size in All Editors 把字号恢复到调之前的大小。没有默认快捷键，Keymap 页和 Find Action 里有。

## 进度

- 2026-12-18：
  - `Settings` 加 `editor_font_reset_tenths`（settings.conf 的 `editor_font_size_to_reset`，没有时不写）和 `editor_font_reset()`。
    `step_editor_font`（Alt+Shift+. / ,）第一次调字号前记下原来的字号；设置页改了字号就清掉，以设置页的为准。
  - `editing::ResetFontSizeGlobal`（`FileEditor::reset_font_size_global`）把字号恢复到记下的大小并清掉记录；Keymap 条目
    “Reset Font Size in All Editors”（IntelliJ id `EditorResetFontSizeGlobal`，没有默认键），Find Action 里也能找到。
  - 坑：vendor/gpui-component 的 `Editor` 元素自己设了 `.text_size(theme.mono_font_size)`（13px），盖掉了外层 div 的字号，
    所以编辑器字号一直不跟设置和 Alt+Shift+. 变。现在 file_editor.rs 里直接给 `Editor` 设 `diff_panes::font_size()`，
    sticky lines、Quick Definition、Context Info、Find in Files / Find 弹窗 / Search Everywhere 的预览也一样。默认字号因此从 13 变成设置里的 12.5。
  - Linux Xvfb 实测：Alt+Shift+. 三次编辑器字号明显变大，settings.conf 里是 `editor_font_size=15.5`、`editor_font_size_to_reset=12.5`；
    Find Action 执行 Reset Font Size in All Editors 后回到 12.5，`editor_font_size_to_reset` 被删掉。
  - 剩下：只改当前编辑器的 Increase / Decrease / Reset Font Size（非 global）。
