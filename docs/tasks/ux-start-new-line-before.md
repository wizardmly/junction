---
id: ux-start-new-line-before
title: Start New Line Before Current（Ctrl+Alt+Enter）
features: docs/FEATURES.md 第 49 节
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-start-new-line-before
pr: 515
claimed: 2026-12-11
files: vendor/gpui-base/src/input/base/state.rs, src/ui/file_editor/editing.rs, src/ui/file_editor.rs, src/ui/keymap.rs, docs/FEATURES.md
---

## 要做什么

Android Studio 的 Start New Line Before Current（`EditorStartNewLineBefore`，Ctrl+Alt+Enter，macOS ⌥⌘↩）在当前行上面开一个空行，光标停在新行该有的缩进处。Junction 还没有这个动作。

## 进度

- 2026-12-11：
  - vendor `InputState::start_new_line_before`：按行去重后在每行行首插入“缩进 + 换行”，缩进用 End on blank line 的 `proper_indent(row, "")`（`smart_end` 关掉或非代码编辑器时为空，同 IntelliJ 先 Enter 再 End 的结果），一个事务、一步撤销，活动光标所在行排第一。
  - `editing::StartNewLineBefore` 动作、Ctrl+Alt+Enter（macOS Cmd+Alt+Enter，IntelliJ 的 Mac keymap 由 $default 把 control 换成 meta）、Keymap 表条目 `EditorStartNewLineBefore`；只读文件给只读提示。
  - 测试：vendor `test_start_new_line_before_current`；Xvfb 里在 `println` 行和 `}` 行上按 Ctrl+Alt+Enter，新行分别缩进 8 格和 4 格，和 IntelliJ 一致。
