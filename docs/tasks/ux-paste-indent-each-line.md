---
id: ux-paste-indent-each-line
title: 粘贴多行代码时按所在位置调整每行缩进
features: 编辑器 › 剪贴板
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-paste-indent-each-line
pr:
claimed: 2026-12-12
files: vendor/gpui-base/src/input/base/state.rs, src/domain/reformat.rs, src/ui/file_editor.rs
---

## 要做什么

照 IntelliJ 的 `PasteHandler.doPasteAction` 和 `DefaultTypingActionsExtension.indentEachLine`（Smart Keys 里 Reformat on paste
的默认值 “Indent each line”）：在 Java / Kotlin 文件里粘贴多行代码后，粘贴进来的每一行的缩进按它所在的位置重新算（和
Reformat Code 一样的缩进规则），只改行首空白，粘贴和调整是一次撤销。现在粘贴的代码保持剪贴板里原来的缩进，常常对不齐。

## 进度
