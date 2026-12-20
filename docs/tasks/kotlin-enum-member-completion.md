---
id: kotlin-enum-member-completion
title: Kotlin 枚举值 / 枚举类名后的成员补全
features: [代码补全]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/kotlin-enum-member-completion
pr: 704
claimed: 2026-12-20
files: [src/infra/index_code_model.rs, src/domain/completion.rs]
---

## 要做什么

Xvfb 实测（nowinandroid SettingsViewModel.kt）发现：枚举值 `themeBrand.` 的补全列出了 `ANDROID` / `DEFAULT`（Kotlin 里枚举常量不能通过值访问，IntelliJ 不列），却没有 `name` / `ordinal` / `compareTo`。照 IntelliJ 修：值上列 `kotlin.Enum` 的成员，类名上在常量后列 `entries` / `valueOf` / `values`。

## 进度

### 2026-12-20

- 认领。
- 做完。`IndexCodeModel::members` 里“没有声明文本时两边都列”的分支漏了枚举常量：Kotlin 枚举常量在 `completion_texts` 里没有条目，所以值访问也列了它们；现在枚举常量不走这个分支，只在类名访问时列。新增 `domain::completion::kotlin_enum_members(name, type_access, scope)`：值访问 `compareTo(other: E)` / `name` / `ordinal`（`Scope::Library`，排在枚举自己的成员后、`Scope::AnyValue` 前）；类名访问 `entries` / `valueOf(value: String)` / `values()`（和枚举同一个 scope）。只对 Kotlin 文件、`depth == 0`（接收者本身是枚举）加。测试 `an_enum_value_has_name_and_ordinal_not_the_entries`（改回旧逻辑时失败）。
- 顺带看了 `viewModelScope`：它是 androidx lifecycle 库里的扩展属性，本机没有 androidx 的库源码，没法在 Xvfb 里验证，留给有 Gradle 缓存的机器。
- 剩下：Java 里枚举的 `name()` / `ordinal()`（Java 枚举继承 `java.lang.Enum`，要读 JDK 源码）。
