---
id: ux-start-new-line-indent
title: Start New Line（Shift+Enter）按 Enter 的规则缩进
features: docs/FEATURES.md 第 49 节
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-start-new-line-indent
pr:
claimed: 2026-12-11
files: vendor/gpui-base/src/input/base/state.rs, src/ui/file_editor/editing.rs, src/domain/line_edit.rs, docs/FEATURES.md
---

## 要做什么

Start New Line（Shift+Enter）现在自己算缩进：沿用当前行的缩进，行末是 `{` `(` `[` 时固定加 4 个空格。这样在缩进是 2 格或 Tab 的文件里会多出 4 格，XML 的开始标签、Kotlin 的 `->` 等 Enter 认得的情况它都不认。IntelliJ 的 `StartNewLineAction` 是把光标移到行尾再执行 Enter，所以缩进和在行尾按 Enter 完全一样。

## 进度
