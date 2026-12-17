---
id: ux-javadoc-brace-match
title: Javadoc 里的花括号配对高亮
features: [M9]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-javadoc-brace-match
pr:
claimed: 2026-12-17
files: [src/index/brace_match.rs]
---

## 要做什么

括号配对高亮和 Move Caret to Matching Brace 现在跳过所有注释。IntelliJ 的 `JavaBraceMatcher` 还配对 Javadoc 的 `DOC_INLINE_TAG_START` / `DOC_INLINE_TAG_END`：`/** … */` 里的 `{` 和 `}`（`{@link Foo}`、`{@code …}`，`_JavaDocLexer.flex` 里不带 `@` 的 `{` 也是这个记号）。`{@code` / `{@literal` 里的文字中成对的花括号算文字，不参与配对。照着做。

不做：Java 23 的 `///` Markdown 文档注释（Android 项目的语言级别用不到）；KDoc 的 `KDOC_LPAR` / `KDOC_RPAR`（手边没有 KDoc 词法的源码，拿不准它在哪些地方切出括号）。

## 进度
