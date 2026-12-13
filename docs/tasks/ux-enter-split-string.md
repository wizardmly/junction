---
id: ux-enter-split-string
title: 字符串中间按 Enter 照 IntelliJ 拆成 `"foo" +` 和 `"bar"` 两行
features: 编辑器 Enter（字符串）
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-enter-split-string
pr:
claimed: 2026-12-13
files: vendor/gpui-base/src/input/base/state.rs, docs/FEATURES.md
---

## 要做什么

Java / Kotlin 里光标在普通字符串中间按 Enter，现在直接把字符串断成两行（代码坏掉）。照 IntelliJ 的 `EnterInStringLiteralHandler`（Java）和 `KotlinEnterHandler.preprocessEnterInStringLiteral`：拆成 `"foo" +`，下一行续行缩进写 `"bar"`，光标在新字符串的引号后。

- 光标在转义序列中间时挪到转义后面再拆；
- 字符串后面紧跟 `.`（`"foobar".length()`）时整个拼接加括号；
- 不拆：原始字符串 / 文本块（`"""`）、字符字面量、Kotlin 的 `${…}` 和 `$name` 里面、光标在开头引号前。

用例：Kotlin `editor/enterHandler/SplitStringByEnter*`（6 个）。

## 进度
