---
id: ux-code-block-start-end
title: Ctrl+[ / Ctrl+] 改成 Move Caret to Code Block Start / End
features: docs/FEATURES.md 第 49 节
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-code-block-start-end
pr:
claimed: 2026-12-11
files: src/index/brace_match.rs, src/ui/file_editor/brace_match.rs, src/ui/file_editor.rs, src/ui/keymap.rs, src/ui/workspace/search.rs, vendor/gpui-base/src/input/base/state.rs, docs/FEATURES.md
---

## 要做什么

对照 IntelliJ 默认 keymap 的编辑器动作，发现 Ctrl+[ / Ctrl+] 在 Junction 里是组件库自带的减少 / 增加缩进，而 Android Studio 里是 Move Caret to Code Block Start / End（`EditorCodeBlockStart` / `EditorCodeBlockEnd`，加 Shift 带选区；macOS 是 ⌥⌘[ / ⌥⌘]）。macOS 上组件库的 Cmd+[ / Cmd+] 还盖住了 Back / Forward。

## 进度
