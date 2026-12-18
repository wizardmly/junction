---
id: ux-find-word-at-caret
title: Find Word at Caret（Ctrl+F3 / Ctrl+Shift+F3）
features: [M9]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-find-word-at-caret
pr:
claimed: 2026-12-18
files: [src/domain/find_word.rs, src/ui/file_editor/editing.rs, src/ui/file_editor.rs, src/ui/keymap.rs]
---

## 要做什么

IntelliJ 的 `FindWordAtCaret` / `FindPrevWordAtCaret`（$default 键 Ctrl+F3 / Ctrl+Shift+F3，macOS 没有默认键）：`FindUtil.findWordAtCaret` 取选区，没有选区时取光标处的标识符（`isJavaIdentifierPart`），区分大小写、不限整词地从光标往下（往上）找下一处，选中它并把光标放到末尾；查找栏开着时把它的文字换成这个词，之后 F3 / Shift+F3 接着找；找不到时在光标下提示 `"xxx" not found`，上面还有的话加 “press F3 to search from the top”。Junction 现在没有。

## 进度
