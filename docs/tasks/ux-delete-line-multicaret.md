---
id: ux-delete-line-multicaret
title: Delete Line 照 IntelliJ：每个光标都删、光标保留列
features: [M9]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-delete-line-multicaret
pr:
claimed: 2026-12-17
files: [src/domain/line_edit.rs, src/ui/file_editor.rs]
---

## 要做什么

Delete Line（Ctrl+Y）现在只删主光标所在的行，删完光标到下一行行首。IntelliJ 的 `DeleteLineAction`（测试数据 `platform-tests/testData/editor/multiCaret/EditorDeleteLine-*.txt`）：

- 每个光标（选区）的行都删，行范围重叠或相邻的光标一起删一次；
- 删完光标留在原来的列，落在顶上来的那一行（行不够长时到行尾），删最后一行时落在上一行；
- 选区结束在行首时不删那一行；光标在折叠起来的代码上时整段折叠一起删（`getNotFoldedLineStartOffset` / `EndOffset`）。

## 进度
