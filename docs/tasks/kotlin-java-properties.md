---
id: kotlin-java-properties
title: Kotlin 里用属性写法访问 Java 的 getter / setter
features: 编辑器 / 补全、导航（Go to Declaration）、类型推断
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/kotlin-java-properties
pr: 739
claimed: 2026-12-23
files: src/domain/java_in_kotlin.rs, src/index/java_properties.rs, src/index/kotlin_types.rs, src/index/nav.rs, src/infra/index_code_model.rs, src/domain/completion.rs
---

## 要做什么

- `context.resources`、`view.text = "a"`：补全列成属性（`resources (from getResources())`），不再列 `getResources()`，Ctrl+B 到 getter，赋值时到 setter，后面接 `.` 时类型也对。
- `val r = context.getResources()` 之后 `r.` 有补全。
- Java 方法在 Kotlin 文件里按 Kotlin 的写法显示（`startActivity(intent: Intent!)`、`Unit`）。

## 进度

### 2026-12-23

- 认领。
- `domain/java_in_kotlin.rs`：`property` / `getters` / `setter` 是编译器的命名规则（`getURL` → `url`，`isDirty` → `isDirty`），`shown_type` 是 IntelliJ 显示的 Kotlin 写法（带 `!`），`plain_type` 是推断用的写法，`is_not_property` 照 `NotPropertiesService`。
- `kotlin_types::callee` 以前只看 Kotlin 声明，现在也看接收者的 Java 成员（`java_types::in_kotlin` 读出签名），没有同名成员时再找 getter。JDK 和 Kotlin 同名的类用 `java_interop::Seen` 过滤，所以 `list.first { }` 不会到 `List.getFirst()`。
- `nav::java_accessors`：Ctrl+B，按 `=` / `+=` 选 setter 还是 getter；别的文件里的 private Java 成员不算（Java bean 都有和属性同名的 private 字段）。
- 补全：`IndexCodeModel::members` 收集后由 `as_properties` 改写；`Candidate::aliases` 让 `getRes` 找到 `resources`；`CodeContext::inherited` 是光标外面的类和它们的父类，用来判断 `protected`。
- `index/java_properties.rs`：Find Usages 的属性用法。
- 对比：Java 33031 个名字、nowinandroid 10143 个名字，跳转结果只有 3 处变化，都是从多个候选变成正确的一个；用时不变。
- 没做：Java getter / setter 改名时改 Kotlin 的属性写法（docs/tasks/java-accessor-rename.md）；接 lambda 的 Java 方法（`setOnClickListener { }`）的补全项；Java 文件里列 Kotlin 属性的 `getTitle()`。
