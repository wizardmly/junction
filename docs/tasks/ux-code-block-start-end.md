---
id: ux-code-block-start-end
title: Ctrl+[ / Ctrl+] 改成 Move Caret to Code Block Start / End
features: docs/FEATURES.md 第 49 节
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-code-block-start-end
pr: 516
claimed: 2026-12-11
files: src/index/brace_match.rs, src/ui/file_editor/brace_match.rs, src/ui/file_editor.rs, src/ui/keymap.rs, src/ui/workspace/search.rs, vendor/gpui-base/src/input/base/state.rs, docs/FEATURES.md
---

## 要做什么

对照 IntelliJ 默认 keymap 的编辑器动作，发现 Ctrl+[ / Ctrl+] 在 Junction 里是组件库自带的减少 / 增加缩进，而 Android Studio 里是 Move Caret to Code Block Start / End（`EditorCodeBlockStart` / `EditorCodeBlockEnd`，加 Shift 带选区；macOS 是 ⌥⌘[ / ⌥⌘]）。macOS 上组件库的 Cmd+[ / Cmd+] 还盖住了 Back / Forward。

## 进度

- 2026-12-11：
  - `index::brace_match::Code::block_start` / `block_end`：照 `CodeBlockUtil.calcBlockStart/EndOffsetFromBraceMatcher`，只认代码里的 `{` `}`；起点上的括号不计数（IntelliJ 的 `moved` 标志），所以连按会一层层往外走。
  - `FileEditor::code_block(end, select)`（`ui/file_editor/brace_match.rs`），动作 `CodeBlockStart` / `CodeBlockEnd` / 两个 WithSelection，绑定 Ctrl+[ / Ctrl+]（macOS Cmd+Alt+[ / ]），加 Shift 带选区；Keymap 表 4 条、Find Action 2 条。
  - vendor `InputState::select_between(anchor, head)`：设一个带方向的选区并滚动到光标。去掉 vendor 里 Ctrl+[ / Ctrl+]（macOS Cmd+[ / Cmd+]）绑到 Outdent / Indent 的 4 个键，macOS 上 Cmd+[ / Cmd+] 回到工作区的 Back / Forward。
  - 测试：`move_caret_to_code_block_start_and_end`；Xvfb 里 Ctrl+] / Ctrl+[ / Ctrl+Shift+] 的位置和选区对。
  - 没做：IntelliJ 在有缩进参考线时先按参考线跳（`getCaretIndentGuide`），以及 `CodeBlockProvider` / `CodeBlockSupportHandler`（结构化语言）那条路。
