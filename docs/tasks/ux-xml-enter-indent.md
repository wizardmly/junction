---
id: ux-xml-enter-indent
title: XML / HTML 里 Enter、空行按 End、Backspace 按标签层级缩进
features: docs/FEATURES.md 第 49 节
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-xml-enter-indent
pr: 510
claimed: 2026-12-11
files: vendor/gpui-base/src/input/editor/language_config.rs, vendor/gpui-component/src/input/language_config.rs, docs/FEATURES.md
---

## 要做什么

XML / HTML 里在 `<LinearLayout ...>` 后按 Enter，新行和它同一缩进，IntelliJ（格式化器给的缩进）会多缩一级。同样的近似也用在空行按 End（Smart Keys “End on blank line moves caret to indent position”）和 Unindent on Backspace 上：子元素那一行的空行按 End 会把原有的 4 格缩进换成 0 格。原因是 xml / html 没有缩进规则，只看行尾的 `{` `(` `[`。给它们加上：行尾是没关的开始标签就多缩一级（不含 `/>`、结束标签、注释，HTML 的空元素 `<br>`、`<meta>` 等不算），`</` 开头的行少一级。

## 进度

- 2026-12-11：vendor `IndentationRules` 加 `except_increase_pattern`（匹配到时不多缩进）和 `IndentationRules::markup(html)`：增加规则 `<[^/!?<>\s][^<>]*>\s*$`，减少规则 `^\s*</`，例外 `/>` 结尾，HTML 再加空元素。gpui-component 的 `default_language_config` 给 "xml"、"html" 用上。Enter（`indent_of_next_line_at`）、空行按 End 和 Unindent on Backspace（`proper_indent`）都走 `opens_indent` / `closes_indent`，一起修好。vendor 测试 `markup_indents_after_an_open_start_tag`。Xvfb：XML 子元素那一行空行按 End 保持 4 格，`<list>` 后 Enter 缩 4 格；HTML `<meta charset>` 后 Enter 不缩进，`<head>` 后缩 4 格。
