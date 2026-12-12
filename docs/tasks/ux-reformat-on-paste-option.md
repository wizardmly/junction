---
id: ux-reformat-on-paste-option
title: Smart Keys 页加 Reformat on paste 选项（None / Indent block / Indent each line / Reformat block）
features: 设置 › Smart Keys；编辑器 › 剪贴板
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-reformat-on-paste-option
pr: 575
claimed: 2026-12-12
files: src/domain/reformat.rs, src/settings.rs, src/ui/settings_dialog.rs, src/ui/file_editor.rs
---

## 要做什么

照 IntelliJ 的 `EditorSmartKeysConfigurable`（“Reformat on paste:” 下拉，`CodeInsightSettings.REFORMAT_ON_PASTE`，默认 Indent each
line）和 `DefaultTypingActionsExtension`：None 不调整；Indent block 按第一行（或第一个非空行）该有的缩进整体平移，保留行间
相对缩进（`indentBlockWithFormatter`）；Indent each line 是 #559 做的；Reformat block 先逐行缩进再按 Reformat Code 格式化粘贴的行。

## 进度

- 2026-12-12：做完。`src/domain/reformat.rs`：`PasteReformat`（四种，`label` / `key`，默认 IndentEachLine）、`paste_edits(mode, ...)`
  分派；`paste_block_edits` 照 `indentBlockWithFormatter` 的几种情况（接在文字后、整块从代码开始、从空白开始时按第一行的缩进差平移
  或去掉多余空白、以换行结尾时还原行剩下部分的缩进）；Reformat block 先 `paste_indent_edits` 再对粘贴的行 `reformat_indented`，
  和原文比出一处替换。`settings.rs` 存 `diff_reformat_on_paste`；`settings_dialog.rs` 的 `paste_picker` 下拉放在 Unindent on Backspace
  下面，搜索关键词加上；`FileEditor::apply_indent` 按设置装钩子（None 不装），设置改了就重装。
  单元测试 `paste_block_and_reformat`；Linux Xvfb 实测：设成 Indent block 后粘贴相对缩进多 2 格的三行，整块平移且多出的 2 格保留；
  设置页搜 “Reformat on paste” 能找到下拉。
