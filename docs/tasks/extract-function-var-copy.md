---
id: extract-function-var-copy
title: 提取函数里改参数的副本改名；根模块编译失败通知写项目名
features: 提取方法、后台编译
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/extract-function-var-copy
pr:
claimed: 2026-12-27
files: src/domain/extract_method.rs, src/ui/compile_service.rs, src/ui/workspace/mod.rs
---

## 要做什么

实测发现：
- Kotlin Extract Function 抽出 `sum += …` 时生成 `var sum = sum`（遮蔽参数，编译器告警）；
  IntelliJ 起新名 `var sum1 = sum`，函数体里用 `sum1`（`parametersUtil.kt` 的 `mirrorVarName`）。
- 根模块编译失败的通知标题是 “Compilation of : failed”。

## 进度
