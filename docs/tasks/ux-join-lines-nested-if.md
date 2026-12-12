---
id: ux-join-lines-nested-if
title: Join Lines 把嵌套的 if 合成一个（条件用 && 连起来）
features: 编辑器 › Join Lines
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-join-lines-nested-if
pr:
claimed: 2026-12-12
files: src/domain/line_edit.rs
---

## 要做什么

照 IntelliJ Java 的 `NestedIfJoinLinesHandler` 和 Kotlin 的 `MergeIfsUtils.mergeNestedIf`：外层 `if (a) {` 的块里只有一个
没有 `else` 的 `if (b) …`、外层也没有 `else` 时，在外层那行 Join Lines 合成 `if (a && b) …`，里层的代码往外缩一级，
外层的 `}` 去掉；`||` 等优先级低的条件加括号。

## 进度
