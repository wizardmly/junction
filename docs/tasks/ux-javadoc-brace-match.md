---
id: ux-javadoc-brace-match
title: Javadoc 里的花括号配对高亮
features: [M9]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-javadoc-brace-match
pr: 629
claimed: 2026-12-17
files: [src/index/brace_match.rs]
---

## 要做什么

括号配对高亮和 Move Caret to Matching Brace 现在跳过所有注释。IntelliJ 的 `JavaBraceMatcher` 还配对 Javadoc 的 `DOC_INLINE_TAG_START` / `DOC_INLINE_TAG_END`：`/** … */` 里的 `{` 和 `}`（`{@link Foo}`、`{@code …}`，`_JavaDocLexer.flex` 里不带 `@` 的 `{` 也是这个记号）。`{@code` / `{@literal` 里的文字中成对的花括号算文字，不参与配对。照着做。

不做：Java 23 的 `///` Markdown 文档注释（Android 项目的语言级别用不到）；KDoc 的 `KDOC_LPAR` / `KDOC_RPAR`（手边没有 KDoc 词法的源码，拿不准它在哪些地方切出括号）。

## 进度

- 2026-12-17：`src/index/brace_match.rs` 加了 `Kind::Doc` 和 `doc_braces`：Java 文件里以 `/**` 开头的注释（`/**/` 除外）中每个 `{` `}` 都是一个括号记号，`{@code` / `{@literal` 后面的文字里自己成对的花括号跳过（同 flex 的 `myLiteralTextContentBracesLevel`）。和代码括号种类不同，所以不会互相配上；Move Caret to Matching Brace 在 `{@link …}` 里跳到它的 `{`。单测 `javadoc_braces_pair_as_intellij`。
  - 顺便量了每次按键时编辑器和工作区的处理耗时（7000 行 Kotlin）：编辑器各项合计约 0.16ms，工作区的 `on_file_editor_event` 约 0.2ms，没有值得改的热点。
  - Xvfb 实测：Doc.java 里光标在 `{@link Math#addExact(int, int)}` 后面时两个花括号高亮；光标在 `{@code if (a) { b(); }}` 里按 Ctrl+Shift+M 跳到外层 `{` 前，高亮外层一对，里面的 `{ }` 不高亮。
  - 没做：`///` Markdown 文档注释（Java 23）、KDoc 的 `KDOC_LPAR` / `KDOC_RPAR`。
