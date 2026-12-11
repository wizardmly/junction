---
id: ux-start-new-line-indent
title: Start New Line（Shift+Enter）按 Enter 的规则缩进
features: docs/FEATURES.md 第 49 节
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-start-new-line-indent
pr: 514
claimed: 2026-12-11
files: vendor/gpui-base/src/input/base/state.rs, src/ui/file_editor/editing.rs, src/domain/line_edit.rs, docs/FEATURES.md
---

## 要做什么

Start New Line（Shift+Enter）现在自己算缩进：沿用当前行的缩进，行末是 `{` `(` `[` 时固定加 4 个空格。这样在缩进是 2 格或 Tab 的文件里会多出 4 格，XML 的开始标签、Kotlin 的 `->` 等 Enter 认得的情况它都不认。IntelliJ 的 `StartNewLineAction` 是把光标移到行尾再执行 Enter，所以缩进和在行尾按 Enter 完全一样。

## 进度

- 2026-12-11：
  - vendor `InputState::start_new_line`：关掉补全弹窗，每个光标移到所在逻辑行的行尾（同一行的去重，活动光标所在行排第一），再调 `enter()`，所以缩进、多光标、撤销都和 Enter 一样。
  - `FileEditor::start_new_line` 改调它（只读文件给只读提示）；删掉 `line_edit::start_new_line`（固定 4 格的旧算法）和它的测试。Complete Current Statement 在非 Java / Kotlin 文件里退回 Start New Line，也跟着用上 Enter 的缩进。
  - 测试：vendor `test_start_new_line_enters_at_line_end`；Xvfb 里 2 格缩进的 Kotlin 文件在 `if (…) {` 行中间按 Shift+Enter，新行缩进 4 格（以前是 6 格）。
