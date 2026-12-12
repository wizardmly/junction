---
id: ux-reformat-on-paste-option
title: Smart Keys 页加 Reformat on paste 选项（None / Indent block / Indent each line / Reformat block）
features: 设置 › Smart Keys；编辑器 › 剪贴板
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-reformat-on-paste-option
pr:
claimed: 2026-12-12
files: src/domain/reformat.rs, src/settings.rs, src/ui/settings_dialog.rs, src/ui/file_editor.rs
---

## 要做什么

照 IntelliJ 的 `EditorSmartKeysConfigurable`（“Reformat on paste:” 下拉，`CodeInsightSettings.REFORMAT_ON_PASTE`，默认 Indent each
line）和 `DefaultTypingActionsExtension`：None 不调整；Indent block 按第一行（或第一个非空行）该有的缩进整体平移，保留行间
相对缩进（`indentBlockWithFormatter`）；Indent each line 是 #559 做的；Reformat block 先逐行缩进再按 Reformat Code 格式化粘贴的行。

## 进度
