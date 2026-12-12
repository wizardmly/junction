---
id: ux-join-lines-nested-if
title: Join Lines 把嵌套的 if 合成一个（条件用 && 连起来）
features: 编辑器 › Join Lines
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-join-lines-nested-if
pr: 545
claimed: 2026-12-12
files: src/domain/line_edit.rs
---

## 要做什么

照 IntelliJ Java 的 `NestedIfJoinLinesHandler` 和 Kotlin 的 `MergeIfsUtils.mergeNestedIf`：外层 `if (a) {` 的块里只有一个
没有 `else` 的 `if (b) …`、外层也没有 `else` 时，在外层那行 Join Lines 合成 `if (a && b) …`，里层的代码往外缩一级，
外层的 `}` 去掉；`||` 等优先级低的条件加括号。

## 进度

- 2026-12-12：做完。`src/domain/line_edit.rs` 新增 `nested_if`（在 `smart_join` 里最先试）、`if_header`（拆出 `if (` 后的条件和剩下的部分）、
  `and_operand`（顶层有 `||` 时加括号，Java 里 `?`、赋值 `=` 也加）。外层可以带花括号、不带花括号或是 `} else if`；里层可以是
  `if (b) {` … `}` 或一行的 `if (b) stmt`。外层 `}` 后跟 `else`、里层有 `else`、块里还有别的语句时都不合，退回普通 Join Lines。
  光标落在 `&&` 后面（IntelliJ 的位置）。原来 Kotlin 的 `unwrap_block` 跳过里面是 `if` 的块，现在这种情况由 `nested_if` 处理。
  单元测试在 `joins_comments_and_declarations`；Linux Xvfb 实测 Java 带花括号的嵌套 if、Kotlin 带 `||` 的一行 if。
