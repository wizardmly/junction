---
id: ux-join-lines-elvis
title: Kotlin Join Lines 把初始化和紧跟的判空 if 合成 elvis
features: 编辑器 › Join Lines
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-join-lines-elvis
pr: 546
claimed: 2026-12-12
files: src/domain/line_edit.rs
---

## 要做什么

照 Kotlin 插件的 `JoinInitializerAndIfToElvisHandler`（`FoldInitializerAndIfUtil.prepareData` / `joinLines`）：在
`val x = foo()` 那行 Join Lines，下一条语句是 `if (x == null) return`（`null == x`、`x !is T`、带花括号的单条语句同样）
时合成 `val x = foo() ?: return`；`!is T` 时成 `foo() as? T ?: return`。`if` 里要是跳出的语句（`return`、`throw`、
`break`、`continue`），不能用到这个变量，`if` 没有 `else`。

## 进度

- 2026-12-12：做完。`src/domain/line_edit.rs` 新增 `kotlin_elvis`（在 `smart_join` 的 Kotlin 分支里，`join_kotlin_property` 之后试）
  和 `balanced`（括号是否配平，字符串里的不算）。初始化表达式要在一行里写完（括号配平、不以运算符结尾）；已经是
  `a ?: return` 且跳出语句相同的不重复加。`!is T` 时初始化表达式里有空格就加括号再 `as? T`。没写类型的 `var` 不合，
  因为 IntelliJ 这时会补上推断的类型，我们没有类型信息；这种情况和其他不满足的情况一样退回原来的 `; ` 连接。
  单元测试在 `joins_comments_and_declarations`；Linux Xvfb 实测带花括号的 `if (x == null) { return 0 }`，光标位置也对。
