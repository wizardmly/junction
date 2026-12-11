---
id: ux-html-tags
title: HTML 文件的标签配对高亮和自动补结束标签
features: docs/FEATURES.md 第 9 节（XML 里自动补结束标签）、第 49 节
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-html-tags
pr:
claimed: 2026-12-11
files: src/index/xml_brace.rs, src/index/xml_typed.rs, src/ui/file_editor.rs, src/ui/file_editor/brace_match.rs, docs/FEATURES.md
---

## 要做什么

`.html` / `.htm` 文件里光标在标签上不高亮配对的标签，Ctrl+Shift+M 不跳；输入 `>` 也不补结束标签、`</` 不补全。IntelliJ 的 HtmlBraceMatcher、XmlGtTypedHandler / XmlSlashTypedHandler 在 HTML 里都管用，只是：标签名不分大小写；空元素（`BasicHtmlUtil.EMPTY_TAGS_MAP`：br、img、input、meta、link、hr…）不补结束标签、`</` 时也不算没关的标签；`<script>` / `<style>` 里是脚本和样式，不当标签看。照着把 XML 的实现扩到 HTML。

## 进度
