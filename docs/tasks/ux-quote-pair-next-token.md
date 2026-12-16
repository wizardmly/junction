---
id: ux-quote-pair-next-token
title: Java / Kotlin 输引号时照 IntelliJ 的 QuoteHandler 决定补不补
features: 49. 编辑器基础操作
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-quote-pair-next-token
pr: 602
claimed: 2026-12-16
files: vendor/gpui-base/src/input/base/state.rs
---

## 要做什么

照 IntelliJ 的 `TypedQuoteImpl.handleQuote` + `JavaQuoteHandler` / `KotlinQuoteHandler`：Java、Kotlin 里输 `"` `'` 时

- 不看前一个字符（现在通用规则在字母、数字后不补）；
- Kotlin：后一个字符不是标识符字符就补；
- Java：光标后的记号得是空白、注释、字符串、`;` `,` `)` `]` `}` 才补（`JavaQuoteHandler.isAppropriateElementTypeForLiteral`），否则只输一个引号。

## 进度

- 2026-12-16：`InputBaseState::kotlin_typed_pair` 加了 `"` `'` 分支（Java、Kotlin），Kotlin 原有的 `""|` 补成 `""""""` 的分支改成 match guard，不满足时落到新分支。转义的引号、不在代码里的交回通用规则。测试 `test_quote_pairs_like_intellij`。Xvfb 实测：Kotlin `x + |`、`println(|)`、`1|+ 2`、`abc|` 都补；Java `= |;`、`log(a, |)` 补，`x|.y` 不补。
- 坑：Xvfb 实测时先在同一个 Java 文件里留了一个没闭合的 `"`，tree-sitter 的纠错把下面几行都当成字符串，后面的引号就不补了；IntelliJ 的词法按行结束字符串，不会这样。实测时把没闭合的那一处放到最后。
- 没做：Java 文本块 `"""` 输第三个引号时补 `\n"""`（`JavaQuoteHandler.insertClosingQuote`）；`hasNonClosedLiteral` 没照做（Java 里行后面的字符串让新引号正好闭合时 IntelliJ 不补，这里仍补）。
