---
id: ux-quote-pair-next-token
title: Java / Kotlin 输引号时照 IntelliJ 的 QuoteHandler 决定补不补
features: 49. 编辑器基础操作
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-quote-pair-next-token
pr:
claimed: 2026-12-16
files: vendor/gpui-base/src/input/base/state.rs
---

## 要做什么

照 IntelliJ 的 `TypedQuoteImpl.handleQuote` + `JavaQuoteHandler` / `KotlinQuoteHandler`：Java、Kotlin 里输 `"` `'` 时

- 不看前一个字符（现在通用规则在字母、数字后不补）；
- Kotlin：后一个字符不是标识符字符就补；
- Java：光标后的记号得是空白、注释、字符串、`;` `,` `)` `]` `}` 才补（`JavaQuoteHandler.isAppropriateElementTypeForLiteral`），否则只输一个引号。

## 进度
