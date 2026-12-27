---
id: extract-function-var-copy
title: 提取函数里改参数的副本改名；根模块编译失败通知写项目名
features: 提取方法、后台编译
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/extract-function-var-copy
pr: 817
claimed: 2026-12-27
files: src/domain/extract_method.rs, src/ui/compile_service.rs, src/ui/workspace/mod.rs
---

## 要做什么

实测发现：
- Kotlin Extract Function 抽出 `sum += …` 时生成 `var sum = sum`（遮蔽参数，编译器告警）；
  IntelliJ 起新名 `var sum1 = sum`，函数体里用 `sum1`（`parametersUtil.kt` 的 `mirrorVarName`）。
- 根模块编译失败的通知标题是 “Compilation of : failed”。

## 进度

2026-12-27：完成。`extract_method::extract` 里 Kotlin 被赋值的参数另取 `{name}1`（避开其他参数名和
选区里出现的标识符），选区里的用法和 `return` 都改成副本名；`CompileEvent::Failed` 带上
`build_root`，根模块用 `gradle_project_name`。Linux 窗口实测两处。
