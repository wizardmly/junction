---
id: java-completion-kotlin-members
title: Java 文件里的补全：Kotlin 类的成员、静态方法和匿名类里的成员
features: 编辑器 / 补全
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/java-completion-kotlin-members
pr:
claimed: 2026-12-24
files: src/infra/index_code_model.rs, src/index/java_types.rs, src/index/java_interop.rs, src/index/implicit_receivers.rs, src/index/presentation.rs
---

## 要做什么

Java 文件里（对照 IntelliJ 的 light class 和 `JavaCompletionContributor`）：

- Kotlin 类的值 `topic.` 列出 `getTitle()`、`setRead(boolean)`、`component1()`、`copy(…)`，现在列的是属性名 `title`。
- `Topic.` 列出 `Companion`、`const` / `@JvmField` / `@JvmStatic` 的成员；`Topic.Companion.`、`Store.INSTANCE.`、`TopicKt.` 现在什么都不列。
- 静态方法里列出继承来的静态成员，不列要实例的成员；匿名类里列出它父类型的成员。

## 进度

### 2026-12-24

- 认领。
