---
id: ux-permute-lines-disabled
title: 没有两行可排时 Edit › Sort Lines / Reverse Lines 置灰（同 IntelliJ）
features: 自定义标题栏（Edit 菜单）
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-permute-lines-disabled
pr: 490
claimed: 2026-12-10
files: src/domain/line_edit.rs, src/ui/file_editor/editing.rs, src/ui/workspace/menu.rs（几行）
---

## 要做什么

Sort Lines / Reverse Lines 只在至少有两行可排时起作用（任务 ux-edit-sort-reverse-lines），但只有一行的文件、或选区只在一行里时，Edit 菜单项仍然可点，点了什么也不发生。IntelliJ 的 `AbstractPermuteLinesHandler.isEnabledForCaret` 在 `getTargetLineRange` 为空时让它不可用，菜单里显示成灰色。

## 进度

- 2026-12-10：
  - `line_edit::permutes_lines(sel, len, point)`：和 `permute_lines` 同样的取行规则（没有选区是整个文件，选区停在行首时那一行不算），只看首末行号，菜单打开时不用复制整个文本；测试 `permutes_lines_agrees_with_permute_lines` 对几段文本的所有选区和 `permute_lines` 逐一对照。
  - `FileEditor::can_permute_lines`，Edit 菜单里不到两行时 Sort Lines / Reverse Lines 置灰。
  - Linux Xvfb 实测：只有一行的 one.txt 里两项是灰的，两行的 fruits.txt 里可点。
