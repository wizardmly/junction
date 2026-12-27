---
id: kotlin-intentions-opassign
title: Alt+Enter 补两项：String 变量开头的拼接转模板、x = x + y 改 +=
features: 意图操作
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/kotlin-intentions-opassign
pr:
claimed: 2026-12-27
files: src/index/intentions.rs, src/domain/intentions.rs, src/ui/file_editor/fixes.rs
---

## 要做什么

实测发现：`prefix + names.size + out`（`prefix: String`）上 Alt+Enter 没有 “Convert concatenation to template”
（只认字符串字面量开头）；`out = out + x` 上没有 “Replace with '+='”（IntelliJ
`ReplaceWithOperatorAssignmentInspection`）。

## 进度
