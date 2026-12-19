---
id: find-usage-types
title: Find Usages 照 IntelliJ 按用法类型分组（Function call、Value read 等）
features: [M7]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/find-usage-types
pr: 682
claimed: 2026-12-19
files: [src/index/usage_types.rs, src/index/service.rs, src/index/mod.rs]
---

## 要做什么

Find 工具窗口里非声明的用处按语言分成 “Kotlin” / “Java” 组；IntelliJ / AS 默认开着 Group by Usage Type（`UsageTypeGroupingRule`），组名是用法类型：Kotlin 的 Function call、Value read / Value write、Receiver、Callable reference、Usage in import、Parameter type、Supertype 等（`KotlinUsageTypeProvider` / `KotlinK2UsageTypeProvider`），Java 的 New instance creation、Field declaration、Usage in extends/implements clause 等（`JavaUsageTypeProvider`），都不是时为 Unclassified，组按名字排序。照这些规则按语法树给 Kotlin / Java 的每处用法分类。

## 进度

### 2026-12-19

- 认领。
- 做完。
  - `src/index/usage_types.rs`：`Target`（按声明的 `SymbolKind` 分类 / 函数 / 变量，找不到声明时 `Unknown`，按每处的语法猜）和 `usage_type(lang, tree, text, at, target)`，照 `KotlinUsageTypeProvider.getClassUsageType` / `getVariableUsageType`、`KotlinK2UsageTypeProvider.getFunctionUsageType` 和 `JavaUsageTypeProvider.getClassUsageType` 的分支，用 tree-sitter 的节点类型代替 PSI；Java 字段照 `UsageTypeGroupingRule` 的读写判断给 Value read / write，普通方法调用是 Unclassified（IntelliJ 也是）。
  - `CodeIndex::usages`：`classify_usages` 把组名还是语言名的 Kotlin / Java 用处按文件解析一次、换成用法类型，再按（声明在前、组名、路径、行、列）排序，同 `UsageTypeGroup.compareTo` 按名字比；参数 / 局部变量和命名参数那两条提前返回的路径也分类；LSP 确认时只把还是语言名的组改成 “(verified)”。
  - 测试：`usage_types` 的 5 个单元测试（Kotlin 函数 / 属性 / 类、未知目标、Java）。
  - 测过：`cargo test` 1136 通过，release 构建 11 个警告（和 master 一样）；Linux Xvfb 实测见 FEATURES.md 的 Find Usages 一行。
  - 没做：Implicit get / set / invoke / iteration、Property delegation、Delegate、Companion object、Package member access，Java 的 Recursion / Delegate to another instance method / Pattern，其他语言。
