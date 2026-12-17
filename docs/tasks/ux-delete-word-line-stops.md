---
id: ux-delete-word-line-stops
title: Delete to Word Start / End 照 IntelliJ 停在行首行尾和空白边界
features: [M9]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-delete-word-line-stops
pr:
claimed: 2026-12-17
files: [vendor/gpui-base/src/input/base/state.rs]
---

## 要做什么

编辑器里 Ctrl+Delete / Ctrl+Backspace（Delete to Word End / Start）会跨行、跨空白一口气删掉下一个词。IntelliJ 的 `DeleteToWordBoundaryHandler` 用 `EditorActionUtil.getRangeToWordEnd`（`CaretStopPolicy.BOTH`）/ `getRangeToWordStart`（`WORD_START`），两者的行边界都是 `CaretStop.BOTH`（测试数据 `platform-tests/testData/editor/multiCaret/EditorDeleteToWord*.txt`）：

- 光标在行尾按 Ctrl+Delete 只删换行（`text|` + `other` → `text|other`），以前连下一行的词一起删；
- 光标在行首按 Ctrl+Backspace 只删换行，以前连上一行的最后一个词一起删；
- Ctrl+Backspace 最多删到本行行首（`x` / `  |b` → `x` / `|b`）；
- Ctrl+Delete 在空白上只删到下一个词的开头（IDEA-211756：`foo|   bar` → `foo|bar`），以前连 `bar` 一起删；不在行尾时最多删到行尾。

只改代码编辑器（单行输入框等照旧）。

## 进度
