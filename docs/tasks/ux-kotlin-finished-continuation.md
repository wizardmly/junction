---
id: ux-kotlin-finished-continuation
title: Kotlin 语句在续行上写完后 Enter 回到语句开头的缩进
features: 编辑器 › 编辑器的缩进单位
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-kotlin-finished-continuation
pr: 537
claimed: 2026-12-12
files: vendor/gpui-base/src/input/base/state.rs
---

## 要做什么

Java 语句以 `;` 结尾，在续行上写完（`int y = a +` / `        b;`）后按 Enter 已经回到语句开头那行的缩进。
Kotlin 语句不写 `;`：`val y = a +` / `    b`、`val x = list` / `    .filter { it > 0 }` 后按 Enter，
IntelliJ 回到 `val` 那行的缩进，Junction 还留在续行的缩进。

## 进度

- 2026-12-12：vendor `state.rs` 的 `finished_statement_start` 加 `bare` 参数（`finished_statement_indent` 对 Kotlin 传 true）：不以 `;` / `{` 结尾、也没闭合上面的括号时，只要这行是续行（上一行 `goes_on`，或这行以 `.` / `?.` 开头）就算写完，再往上找语句开头；从开头到这行括号没配平（`foo(a,` / `b`）不算。Enter、空行按 End、Unindent on Backspace 都走这里。Linux Xvfb 实测：`val y = a +` / `b`、`val z = list` / `.map(f)`、`val w = a ?:` / `return` 后 Enter 回到 8 列，`foo(a,` / `b` 后留在 12 列。
