---
id: create-function-from-usage
title: Kotlin 里对找不到的函数调用按 Alt+Enter 生成函数（Create function）
features: [M7]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/create-function-from-usage
pr:
claimed: 2026-12-30
files: [src/domain/create_function.rs, src/index/create_function.rs, src/ui/file_editor/fixes.rs]
---

## 要做什么

AS 里在找不到的 `foo(a, b)` 上 Alt+Enter 有 “Create function 'foo'”（以及成员函数、扩展函数版本），Junction 没有。照 Kotlin 插件 `createFromUsage` 的结果做 Kotlin 的函数生成：参数名、参数类型、返回类型从调用处推断。

## 进度
