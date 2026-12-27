---
id: kotlin-intentions-opassign
title: Alt+Enter 补两项：String 变量开头的拼接转模板、x = x + y 改 +=
features: 意图操作
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/kotlin-intentions-opassign
pr: 816
claimed: 2026-12-27
files: src/index/intentions.rs, src/domain/intentions.rs, src/ui/file_editor/fixes.rs
---

## 要做什么

实测发现：`prefix + names.size + out`（`prefix: String`）上 Alt+Enter 没有 “Convert concatenation to template”
（只认字符串字面量开头）；`out = out + x` 上没有 “Replace with '+='”（IntelliJ
`ReplaceWithOperatorAssignmentInspection`）。

## 进度

2026-12-27：完成。`to_template` 的首个操作数现在也认 `String` 类型的简单名字（`receiver_type`，
含构造属性）；新增 `operator_assignment`（`fixes.rs` 的 typed 列表里注册），family
“Replace with operator assignment”。单测 `replaces_with_operator_assignment`，Linux 窗口实测两项。
剩下（未建任务）：左边是 `a.b` / `xs[i]` 的赋值不提供。
