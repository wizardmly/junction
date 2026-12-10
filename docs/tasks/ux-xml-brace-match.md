---
id: ux-xml-brace-match
title: XML 文件里的括号配对高亮和 Move Caret to Matching Brace（同 IntelliJ 的 XmlBraceMatcher）
features: 括号配对高亮和 Move Caret to Matching Brace
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-xml-brace-match
pr: 493
claimed: 2026-12-10
files: src/index/xml_brace.rs（新）, src/index/mod.rs（一行）, src/ui/file_editor/brace_match.rs
---

## 要做什么

括号配对高亮只在代码文件里有，XML（布局、AndroidManifest 等）里光标挨着标签时什么也不亮，Move Caret to Matching Brace 也不动。IntelliJ 的 `XmlBraceMatcher` 把开始标签的 `<` 和它的 `/>` 或结束标签末尾的 `>` 配成一对（标签名严格匹配），属性值的两个引号、`<![CDATA[` 和 `]]>` 也各成一对。

## 进度

- 2026-12-10：
  - `index::xml_brace::XmlBraces`：扫一遍 XML 记下“括号”记号和配对：开始标签的 `<` 配 `/>`，或配同名结束标签末尾的 `>`（按标签名在打开的标签里往回找，中间没关的标签留着不配）；属性值的开、闭引号；`<![CDATA[` 配 `]]>`。注释、`<?…?>`、`<!DOCTYPE…>` 里的都不算；开始标签自己的 `>` 和结束标签的 `</` 不是括号（同 IntelliJ）。光标规则和 `brace_match::Code` 一样：光标前的右括号、光标后的左括号、光标前的左括号、光标后的右括号，挨不上时越过空格 / Tab 再找；Move Caret to Matching Brace 在一对上跳到另一头，否则跳到前面最近的没关的左括号。
  - `file_editor::brace_match` 里的 `Braces`：`.xml` 文件用 `XmlBraces`，高亮改成按记号范围（`/>`、`]]>` 是多个字符）。
  - 4 个单元测试；Linux Xvfb 实测：布局 XML 里光标在 `<LinearLayout` 前时 `<` 和 `</LinearLayout>` 的 `>` 亮，在 `<TextView … />` 行尾时 `<` 和 `/>` 亮。
  - 没做：HTML（IntelliJ 对 `<br>` 等单标签另有规则）；括号加粗（同代码文件，见 FEATURES）。
