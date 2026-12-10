---
id: ux-brace-matching
title: 括号配对高亮和 Move Caret to Matching Brace（Ctrl+Shift+M）
features: 括号配对高亮
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-brace-matching
pr: 476
claimed: 2026-12-10
files: src/index/brace_match.rs（新）, src/ui/file_editor/brace_match.rs（新）, src/ui/file_editor.rs（注册几行）, src/ui/workspace/menu.rs、search.rs、keymap.rs、dialogs/about.rs（注册几行）
---

## 要做什么

Junction 的编辑器没有 AS 的括号配对高亮。照 IntelliJ 的 BraceHighlightingHandler / BraceMatchingUtil：

- 光标挨着 `(` `)` `[` `]` `{` `}` 时，这个括号和配对的括号加背景（新 UI 暗色 #43454A、亮色 #93D9D9，即 MATCHED_BRACE_ATTRIBUTES）。挑哪个括号照 computeHighlightingAndNavigationContext 的顺序：光标前是右括号、光标后是左括号、光标前是左括号、光标后是右括号。光标和括号之间只隔空格 / Tab 时也高亮（updateBraces 的向前 / 向后跳过空白）。注释和字符串里的括号不算。
- Move Caret to Matching Brace（Ctrl+Shift+M，macOS ⌃M，IntelliJ 的 MatchBraceAction）：在括号上就跳到配对的括号（左括号跳到右括号后面，右括号跳到左括号前面），否则跳到包住光标的最近的左括号。放进 Navigate › Navigate in File、keymap、Find Action。

## 进度
