---
id: find-usage-types-more
title: Find Usages 补上 IntelliJ 其余能从语法看出的用法类型
features: 导航 / Find Usages
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/find-usage-types-more
pr:
claimed: 2026-12-19
files:
  - src/index/usage_types.rs
  - src/index/service.rs
---

## 要做什么

接着 find-usage-types（#682）：照 `KotlinK2UsageTypeProvider` / `KotlinUsageTypeProvider` / `JavaUsageTypeProvider`
补上还缺、又能从语法看出的用法类型：Kotlin 的 object 按变量分、Named argument、Delegate、Super type qualifier、
带包名的类限定；Java 的 Recursion、Delegate to super / another instance method（含 parameters changed）、
Nested class access、Pattern、New anonymous inheritor creation。

## 进度

### 2026-12-19

- 认领。
