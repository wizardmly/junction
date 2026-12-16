---
id: ux-java-quote-closing
title: Java 引号补全照 IntelliJ 的 JavaQuoteTest：文本块补 \n"""、行里后面的字符串让新引号闭合时不补、字符串开头不跨过
features: 49. 编辑器基础操作
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-java-quote-closing
pr: 603
claimed: 2026-12-16
files: vendor/gpui-base/src/input/base/state.rs
---

## 要做什么

照 IntelliJ 的 `JavaQuoteTest` / `AbstractBasicJavaQuoteTest` 和 `JavaQuoteHandler`：

- Java 里 `""|` 再输 `"` 补成文本块：`"""` 换行，结束的 `"""` 在语句缩进加续行缩进处，光标在它前面（`insertClosingQuote`）。
- Java 输引号后，同一行后面的字符串都闭合了就不补（`hasNonClosedLiteral`，`"Hello"| world";` → `"Hello""| world";`）。
- Java、Kotlin 里光标正好在一个字符串开头的引号前时，输同样的引号不跨过它（`isClosingQuote` 只认字符串结尾的引号）：`|""` → `"|"""`。

## 进度

- 2026-12-16：`java_text_block_edit`（和 `java_brace_completes_statement` 一起在输入分派里，自带光标位置）、`java_text_block_quote`；`kotlin_typed_pair` 的引号分支里 Java 加了 `java_line_leaves_literal_open`（照 `hasNonClosedLiteral` 扫这一行剩下的字面量，`"""` 在同一行没闭合算没闭合，`//`、`/*` 结束扫描）；`skip_over_target` 里 Java、Kotlin 的引号只在光标处是字符串内部（结尾引号）或自动补出来的时才跨过。测试用的 `CStyleComments` 改成字符串开头也算外面（同 tree-sitter 语境）。测试 `test_quotes_after_java_quote_test_cases`。
- 坑：Xvfb 实测时同一文件里先造出的 `"""`（`P + "|""\n"`）会让后面的 `""|` 输 `"` 不开文本块——IntelliJ 的词法也会把它当成闭合的 `"""`，行为一致，实测时把文本块放在最前。
- 没做：JavaQuoteTest 里 Javadoc `{@snippet}` 属性和 Markdown 注释 `///` 的引号、括号配对。
