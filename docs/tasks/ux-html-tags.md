---
id: ux-html-tags
title: HTML 文件的标签配对高亮和自动补结束标签
features: docs/FEATURES.md 第 9 节（XML 里自动补结束标签）、第 49 节
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-html-tags
pr: 507
claimed: 2026-12-11
files: src/index/xml_brace.rs, src/index/xml_typed.rs, src/ui/file_editor.rs, src/ui/file_editor/brace_match.rs, docs/FEATURES.md
---

## 要做什么

`.html` / `.htm` 文件里光标在标签上不高亮配对的标签，Ctrl+Shift+M 不跳；输入 `>` 也不补结束标签、`</` 不补全。IntelliJ 的 HtmlBraceMatcher、XmlGtTypedHandler / XmlSlashTypedHandler 在 HTML 里都管用，只是：标签名不分大小写；空元素（`BasicHtmlUtil.EMPTY_TAGS_MAP`：br、img、input、meta、link、hr…）不补结束标签、`</` 时也不算没关的标签；`<script>` / `<style>` 里是脚本和样式，不当标签看。照着把 XML 的实现扩到 HTML。

## 进度

- 2026-12-11：`xml_brace` 加了 `XmlBraces::html`、`is_html_void`（照 `BasicHtmlUtil.EMPTY_TAGS_MAP`）、`is_html_raw_text` / `raw_text_end`（script、style 的内容跳到它的结束标签）、`same_name`（HTML 不分大小写）；`xml_typed::Options` 加 `html`，`context` 跳过空元素和 script / style 的内容，`>` 不给空元素补结束标签。`brace_match::markup_of` 定文件是 XML（`.xml`、`.xhtml`）还是 HTML（`.html`、`.htm`），配对高亮和输入钩子都用它。单元测试 `html_names_match_in_any_case_past_empty_elements_and_scripts`、`html_skips_empty_elements_and_scripts`。Xvfb：`<DIV>` 和 `</div>` 高亮配对；输 `<span>` 补 `</span>`，`<img>` 不补，`</` 跳过 `<br>` `<img>` 补成 `</p>` 并按 `<p>` 的缩进对齐。没做：script / style 里的 JS、CSS 括号，可省略结束标签的隐式关闭，多光标。
