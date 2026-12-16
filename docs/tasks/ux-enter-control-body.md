---
id: ux-enter-control-body
title: Kotlin / Java 在 do、else、if (…) 后面拆行时，正文多缩一级；if |( 拆开时条件按续行缩进
features: 49. 编辑器基础操作
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-enter-control-body
pr:
claimed: 2026-12-16
files: vendor/gpui-base/src/input/base/state.rs
---

## 要做什么

照 IntelliJ 的 Kotlin EnterHandler 测试数据（controlFlowConstructions/Do2、ElseIf、While2、IfBeforeCondition、WhileWithCondition、ForWithCondition）：

- 光标在 `do|`、`else|`、`while (t > 0)|`、`if (a)|`、`for (…)|` 后面、后面还有正文时按 Enter，正文到下一行多缩一级（不带花括号的控制语句正文）；后面是 `{` 时不变。
- 光标在 `if |(`、`while |(`、`for |(` 时按 Enter，条件到下一行按续行缩进。

## 进度
