---
id: ux-xml-enter-between-tags
title: XML / HTML 里在 `<a>|</a>` 中间按 Enter 把结束标签挪到下一行
features: docs/FEATURES.md 第 49 节
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-xml-enter-between-tags
pr: 511
claimed: 2026-12-11
files: vendor/gpui-base/src/input/editor/language_config.rs, vendor/gpui-base/src/input/base/state.rs, docs/FEATURES.md
---

## 要做什么

输 `<item>` 补出 `<item>|</item>` 后按 Enter，Junction 只在光标处换行，`</item>` 跟着到下一行、和光标挤在一起。IntelliJ 的 `EnterBetweenXmlTagsHandler`：光标紧跟在开始标签的 `>` 后面、后面紧接着结束标签时，先把结束标签挪到下一行（和开始标签那行同一缩进），光标留在中间新的一行、多缩一级，和 `{|}` 里按 Enter 一样。空元素（HTML 的 `<br>` 等）后面不这样。

## 进度

- 2026-12-11：vendor `IndentationRules::split_on_enter`（`markup` 里打开）和 `LanguageConfig::splits_on_enter(before, after)`：光标前这行以 `>` 结尾且 `opens_indent`、光标后这行以 `</` 开头且 `closes_indent`。`enter()` 的括号拆分（`is_pair`）多认这一种，走同一段“中间一行多缩一级、结束标签回到原缩进”的代码。vendor 测试 `test_enter_between_xml_tags` 和 `markup_indents_after_an_open_start_tag` 里的几条。Xvfb：`<list>` 里输 `<item>` Enter `<name>` Enter `x`，得到逐层缩进、结束标签各占一行。
