---
id: ux-delete-line-multicaret
title: Delete Line 照 IntelliJ：每个光标都删、光标保留列
features: [M9]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-delete-line-multicaret
pr: 634
claimed: 2026-12-17
files: [src/domain/line_edit.rs, src/ui/file_editor.rs]
---

## 要做什么

Delete Line（Ctrl+Y）现在只删主光标所在的行，删完光标到下一行行首。IntelliJ 的 `DeleteLineAction`（测试数据 `platform-tests/testData/editor/multiCaret/EditorDeleteLine-*.txt`）：

- 每个光标（选区）的行都删，行范围重叠或相邻的光标一起删一次；
- 删完光标留在原来的列，落在顶上来的那一行（行不够长时到行尾），删最后一行时落在上一行；
- 选区结束在行首时不删那一行；光标在折叠起来的代码上时整段折叠一起删（`getNotFoldedLineStartOffset` / `EndOffset`）。

## 进度

- 2026-12-17：新加 `domain::line_edit::delete_lines(text, carets, lines)`：照 `DeleteLineAction.getRangeToDelete` 给每个光标算要删的范围（选区非空时末尾退一个字符再取行，带上行尾换行，最后一行改带前面的换行），按起点排序后把重叠或相邻的范围合成一组，一次拼出新文本，再把每组的光标放到删除点所在行的原列（按字符数，行不够长时到行尾）。`FileEditor::delete_line` 改用它，行范围用 `visual_line_range`（折叠起来的代码整段算），`replace_text` 一次替换、一次撤销，再 `set_selection_ranges` 放回所有光标。
  - 单测 `deletes_lines_at_every_caret`：IntelliJ 的 `EditorDeleteLine-before/after`（4 个光标、两组重叠行，删完光标在第 4 / 4 / 6 / 12 列）、删最后一行、选区结束在行首。
  - Xvfb 实测（Tc.kt）：第 4 行第 8 列按 Ctrl+Y，光标落在下一行同一列；把一行移到 `}` 前再删，光标落到 `}` 行末。
  - 列按字符数算，IntelliJ 按视觉列（Tab 展开）算，有 Tab 缩进时可能差几列。
