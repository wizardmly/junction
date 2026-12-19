---
id: find-usage-types-more
title: Find Usages 补上 IntelliJ 其余能从语法看出的用法类型
features: 导航 / Find Usages
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/find-usage-types-more
pr: 686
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
- `usage_types.rs`：
  - `Target::Object`：服务里声明的符号 `detail == "object"`（Kotlin `object`）时用，Kotlin 走 `kotlin_variable`（K2 对 `KaClassKind.OBJECT` 调 `getVariableUsageType`），Java 当类。
  - Kotlin：`explicit_delegation` 的表达式 → Delegate；`value_argument` 第一个子节点后面是 `=` → Named argument；
    `super_expression` 里的类型 → Super type qualifier；`navigation_suffix` 里的类名、所在导航又是外层导航的接收者 → Nested class/object。
  - Java：新 `java_method`：方法里不带限定（或 `this.`）调用、所在方法正是要找的声明 → Recursion；`super.` / 别的对象调用、所在方法同名
    （别的对象还要 `@Override`，代替 IntelliJ 的“有共同父方法”）→ Delegate to super / another instance method，参数个数相同且逐个原样传下去
    才不带 “parameters changed”；其余（包括不同名方法里的 `super.x()`）为 Unclassified。`scoped_type_identifier` 的限定类 → Nested class access；
    带变量名的 instanceof、`type_pattern` / `record_pattern` → Pattern；带 `class_body` 的 `new` → New anonymous inheritor creation。
  - `usage_type` 多一个参数：本文件里这个符号声明的字节位置（`classify_usages` 从 Declarations 组取）。
- 单测 `java_recursion_delegation_nesting_and_patterns`、`kotlin_objects_named_arguments_delegates_and_qualifiers`；原 Java 测试里
  `m` 方法中的 `super.run()` 改为期望 Unclassified（IntelliJ 要求同名）。
- 测过：`cargo test --release` 1138 通过，release 构建 12 个警告（和 master 一样）；Linux Xvfb：`object Registry` 上 Alt+F7 分成 Receiver 2、Value read 1。
- 没做：Implicit get / set / invoke / iteration、Property delegation、Companion object、Constructor delegation reference（要解析）。
