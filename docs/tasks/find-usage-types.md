---
id: find-usage-types
title: Find Usages 照 IntelliJ 按用法类型分组（Function call、Value read 等）
features: [M7]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/find-usage-types
pr:
claimed: 2026-12-19
files: [src/index/usage_types.rs, src/index/service.rs, src/index/mod.rs]
---

## 要做什么

Find 工具窗口里非声明的用处按语言分成 “Kotlin” / “Java” 组；IntelliJ / AS 默认开着 Group by Usage Type（`UsageTypeGroupingRule`），组名是用法类型：Kotlin 的 Function call、Value read / Value write、Receiver、Callable reference、Usage in import、Parameter type、Supertype 等（`KotlinUsageTypeProvider` / `KotlinK2UsageTypeProvider`），Java 的 New instance creation、Field declaration、Usage in extends/implements clause 等（`JavaUsageTypeProvider`），都不是时为 Unclassified，组按名字排序。照这些规则按语法树给 Kotlin / Java 的每处用法分类。

## 进度

### 2026-12-19

- 认领。
