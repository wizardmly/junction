---
id: ux-enter-split-string
title: 字符串中间按 Enter 照 IntelliJ 拆成 `"foo" +` 和 `"bar"` 两行
features: 编辑器 Enter（字符串）
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-enter-split-string
pr: 589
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

- 2026-12-13：vendor `InputBaseState::string_on_enter()`，`enter()` 单光标时排在 `comment_on_enter()` 后、`brace_on_enter()` 前。只对 java / kotlin，光标处 `editing_syntax_context` 是 String 才看；行首就在字符串里（跨行的原始字符串 / 文本块）不拆。模块级函数 `string_split_at(line, at, kotlin)` 按这一行的文字扫描（字符串栈：普通字符串、Kotlin `${…}` 模板，处理转义、`$name`、`"""`、字符字面量、注释），给出字符串的起止和拆分点；拆分点在转义中间时挪到转义后。新行缩进：上一行以 `+` 结尾时保持当前行缩进，否则当前行缩进加 `code_continuation`（没有时加一级缩进）。字符串后紧跟 `.` 时加括号。
- 单测 `test_string_split_at`、`test_enter_splits_strings`（Kotlin `SplitStringByEnter*` 6 个用例，续行缩进按 8 设）。
- 顺带用 Kotlin `editor/enterHandler` 的全部测试数据（除 multilineString、script，带 SET_ 设置的跳过）跑了一遍现在的 Enter（临时 probe，没提交；用按文字扫描的语法上下文、Kotlin 4 格缩进、4 格续行）：197 个里 145 个一致（51 个只差行尾空白），不一致的 52 个主要是：controlFlowConstructions（`if (…)` / `while (…)` / `for` / `when` / `try` / `else` 后按 Enter 的缩进和补 `{}`，18 个）、templates（`${` 后按 Enter，7 个）、contextReceivers（4 个）、emptyBraces 里函数体（4 个）、lambda 箭头后（`{ x ->` 后，4 个）、属性 getter / setter 前（2 个）、SplitStringByEnter（6 个，只差续行缩进大小）。这些留给以后的任务。
