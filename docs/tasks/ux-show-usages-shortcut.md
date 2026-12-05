---
id: ux-show-usages-shortcut
title: Show Usages 快捷键（Ctrl+Alt+F7 / ⌥⌘F7 / Linux Ctrl+Alt+7）
features: [Show Usages]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-show-usages-shortcut
pr: 367
claimed: 2026-12-05
files: [src/ui/file_editor/show_usages.rs, src/ui/file_editor.rs, src/ui/workspace/files.rs, src/ui/workspace/search.rs, src/ui/dialogs/about.rs]
---

## 要做什么

IntelliJ 的 Show Usages（`ShowUsagesAction`）在声明或任意用处上都能用快捷键弹出用法列表。Junction 之前只在声明上按 Ctrl+B 才弹出，没有单独的动作和快捷键。补上这个动作，快捷键照 IntelliJ 各平台的 keymap：Windows `Ctrl+Alt+F7`，macOS `⌥⌘F7`，Linux 用 “Default for XWin” keymap 的 `Ctrl+Alt+7`（`platform/platform-resources/src/keymaps/Default for XWin.xml`，X 会把 Ctrl+Alt+F7 变成切换虚拟终端的键）。

## 进度

- 2026-12-05：新模块 `src/ui/file_editor/show_usages.rs`：`KEYSTROKE` / `LABEL`（按平台），`FileEditor::show_usages` 发出新的 `FileEditorEvent::ShowUsages { text, offset, at }`（`at` 取光标下方，同 Ctrl+B 的弹窗），工作区收到后调用已有的 `show_usages_popup`（只有一处时直接跳过去）。`file_editor.rs` 只加了动作、快捷键和 `on_action` 的注册；Find Action（Code 组）和 Help › Keyboard Shortcuts 加了条目。nowinandroid 上实测：MainActivity.kt 里在用处上按 Ctrl+Alt+7、或从 Find Action 运行，都在光标下方弹出 “Usages of get   176 usages” 列表。Windows / macOS 未实测。
