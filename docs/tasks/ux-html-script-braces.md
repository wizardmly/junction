---
id: ux-html-script-braces
title: HTML 的 script 里 JS 括号配对高亮和 Move Caret to Matching Brace
features: docs/FEATURES.md 第 9 节（括号配对高亮）
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-html-script-braces
pr: 508
claimed: 2026-12-11
files: src/index/xml_brace.rs, src/ui/file_editor/brace_match.rs, docs/FEATURES.md
---

## 要做什么

上一轮 HTML 有了标签配对，但 `<script>` 里的 `(` `)` `[` `]` `{` `}` 不高亮配对，Ctrl+Shift+M 也不跳。IntelliJ 的 HtmlBraceMatcher 在嵌入的脚本里交给 JavaScript 的括号配对。照着做：光标在 script 内容里时按 JavaScript 配括号（注释、字符串里的不算），找不到再按标签。style 里的 CSS 先不做（Junction 没有 CSS 的词法，用 JS 的会把 `url(http://…)` 的 `//` 当注释）。

## 进度

- 2026-12-11：`XmlBraces` 记下每个 `<script>` 内容的范围（`scripts`，`script_at`）；`brace_match::Braces::Html` 的高亮和跳转先在光标所在脚本的切片上用 `Code::new(…, Lang::JavaScript)`，结果加回偏移，找不到再按标签。测试 `html_scripts_match_javascript_braces`（字符串里的 `}` 不算、style 不按 JS、XML 没有脚本）。Xvfb：脚本里 `function f(a) {` 的 `{` 和 `}` 高亮配对，`)` 后按 Ctrl+Shift+M 跳到 `(` 前。没做：style 里的 CSS。
