---
id: java-completion-kotlin-members
title: Java 文件里的补全：Kotlin 类的成员、静态方法和匿名类里的成员
features: 编辑器 / 补全
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/java-completion-kotlin-members
pr: 743
claimed: 2026-12-24
files: src/infra/index_code_model.rs, src/index/light_members.rs, src/index/java_types.rs, src/index/presentation.rs, src/domain/kotlin_in_java.rs
---

## 要做什么

Java 文件里（对照 IntelliJ 的 light class 和 `JavaCompletionContributor`）：

- Kotlin 类的值 `topic.` 列出 `getTitle()`、`setRead(boolean)`、`component1()`、`copy(…)`，现在列的是属性名 `title`。
- `Topic.` 列出 `Companion`、`const` / `@JvmField` / `@JvmStatic` 的成员；`Topic.Companion.`、`Store.INSTANCE.`、`TopicKt.` 现在什么都不列。
- 静态方法里列出继承来的静态成员，不列要实例的成员；匿名类里列出它父类型的成员。

## 进度

### 2026-12-24

- 认领。
- `domain::kotlin_in_java`：访问器的名字（`getter` / `setter`）、文件的类名（`facade`）、Kotlin 类型写成 Java 的（`returned`、`parameter` 带通配符、`parameters`）。
- `index::light_members::of`：一个 Kotlin 声明在 Java 里是哪些成员，按从哪里访问（`Holder`：类、`object`、伴生对象、文件）。修饰符和注解在 `CompletionText.jvm`（`presentation::Jvm`）里。
- `IndexCodeModel`：`light_members` / `light_synthetics`（`INSTANCE`、`Companion`、`values()`、`componentN()`、`copy`）/ `light_only`（没名字的伴生对象、`TopicKt`）；`facades` 按文件名找 `TopicKt`，工程里的文件另看 `@file:JvmName`（按文件版本缓存），库文件只认文件名。
- `java_types::bodies`：光标外面的类体，哪些成员够得着、有没有 `this`；`inherited_members` 按它列继承来的成员。匿名类的类型有几个同名的（`Listener`）时，先取导入的，再取外层类和它父类里的（`nested`）。
- `java_types::indexed`：`setTitle(x)`、`isRead()`、`INSTANCE` 认得 Kotlin 的声明，Kotlin 声明的类型换成 Java 的再接着推断，Ctrl+B 也用它。
- 顺带：Java 文件的补全不再列 Kotlin 顶层的函数、属性和类型别名（打 `ge` 时多出约 40 个用不了的）；`Object` 的方法排在最后。
- 对比 master：Java 语料 2784 处补全，中位耗时不变（`x.` 后 2.4 ms，其他 6.9 → 6.8 ms）；Go to Declaration 3.3 万处里 7 处不同，都变好；Kotlin 的 549 处补全没有不同。Linux Xvfb 实测，Windows 上没有手动试。
- 没做：`internal` 成员在 Java 里带模块名的名字（现在不列）；参数是 value class 的函数会改名，仍按原名列；内层同名方法挡住外层的时，IntelliJ 会补 `Outer.this.`；普通变量的类型有几个同名的嵌套类时仍会都列。
