---
id: ux-xml-brace-match
title: XML 文件里的括号配对高亮和 Move Caret to Matching Brace（同 IntelliJ 的 XmlBraceMatcher）
features: 括号配对高亮和 Move Caret to Matching Brace
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-xml-brace-match
pr:
claimed: 2026-12-10
files: src/index/xml_brace.rs（新）, src/index/mod.rs（一行）, src/ui/file_editor/brace_match.rs
---

## 要做什么

括号配对高亮只在代码文件里有，XML（布局、AndroidManifest 等）里光标挨着标签时什么也不亮，Move Caret to Matching Brace 也不动。IntelliJ 的 `XmlBraceMatcher` 把开始标签的 `<` 和它的 `/>` 或结束标签末尾的 `>` 配成一对（标签名严格匹配），属性值的两个引号、`<![CDATA[` 和 `]]>` 也各成一对。

## 进度
