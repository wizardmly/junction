---
id: ux-java-quote-closing
title: Java 引号补全照 IntelliJ 的 JavaQuoteTest：文本块补 \n"""、行里后面的字符串让新引号闭合时不补、字符串开头不跨过
features: 49. 编辑器基础操作
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-java-quote-closing
pr:
claimed: 2026-12-16
files: vendor/gpui-base/src/input/base/state.rs
---

## 要做什么

照 IntelliJ 的 `JavaQuoteTest` / `AbstractBasicJavaQuoteTest` 和 `JavaQuoteHandler`：

- Java 里 `""|` 再输 `"` 补成文本块：`"""` 换行，结束的 `"""` 在语句缩进加续行缩进处，光标在它前面（`insertClosingQuote`）。
- Java 输引号后，同一行后面的字符串都闭合了就不补（`hasNonClosedLiteral`，`"Hello"| world";` → `"Hello""| world";`）。
- Java、Kotlin 里光标正好在一个字符串开头的引号前时，输同样的引号不跨过它（`isClosingQuote` 只认字符串结尾的引号）：`|""` → `"|"""`。

## 进度
