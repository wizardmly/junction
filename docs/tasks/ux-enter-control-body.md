---
id: ux-enter-control-body
title: Kotlin / Java 在 do、else、if (…) 后面拆行时，正文多缩一级；if |( 拆开时条件按续行缩进
features: 49. 编辑器基础操作
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-enter-control-body
pr: #606
claimed: 2026-12-16
files: vendor/gpui-base/src/input/base/state.rs
---

## 要做什么

照 IntelliJ 的 Kotlin EnterHandler 测试数据（controlFlowConstructions/Do2、ElseIf、While2、IfBeforeCondition、WhileWithCondition、ForWithCondition）：

- 光标在 `do|`、`else|`、`while (t > 0)|`、`if (a)|`、`for (…)|` 后面、后面还有正文时按 Enter，正文到下一行多缩一级（不带花括号的控制语句正文）；后面是 `{` 时不变。
- 光标在 `if |(`、`while |(`、`for |(` 时按 Enter，条件到下一行按续行缩进。

## 进度

- 2026-12-16：完成。`vendor/gpui-base/src/input/base/state.rs` 的 Enter 缩进函数在 code_continuation 一段里加了判断：Kotlin / Java、光标后面还有正文时，用新的 `control_header_before(line_before)`（返回 `ControlHeader::Keyword` / `ControlHeader::Complete`）看光标前是什么。
  - `Keyword`：行末是 `if`、`while`、`for` 关键字（前面不是 `.`），且光标后是 `(` → 加续行缩进。
  - `Complete`：行末是 `else`、`do`，或者 `)` 收的是 `if` / `while` / `for` 的括号 → 多缩一级；光标后是 `{` 或 `/`（注释）时不处理。
  - 单测 `test_enter_splits_a_control_statement_like_intellij`；Kotlin Enter 探针 ok 114 → 117（剩下的 IfBeforeCondition 等只差续行宽度 4 vs 8，是设置差异）。
  - 坑：一开始没排除注释，`else| // c` 被多缩了一级，探针里 ElseWithBraceAndComment 变错，加了 `/` 判断。
  - 没做：Smart Enter（Ctrl+Shift+Enter）还没有。
