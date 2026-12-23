---
id: java-type-inference
title: Java 文件里的类型推断：Ctrl+B、补全、Type Info、参数信息
features: [Go to Declaration, 代码补全, Type Info, Parameter Info]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/java-type-inference
pr: 737
claimed: 2026-12-23
files: [src/index/java_types.rs, src/index/nav.rs, src/index/overloads.rs, src/index/type_info.rs, src/infra/index_code_model.rs, src/ui/file_editor/parameter_info.rs]
---

## 要做什么

- Java 里 `x.load().` 后面是什么类型，以前只看声明那一行猜：链式调用、泛型、lambda 参数、`var` 都推不出来，Ctrl+B 就把全项目同名的成员都列出来，补全也列不出成员。
- 按语法树和索引推断 Java 表达式的类型，给 Ctrl+B、补全、后缀模板、Type Info、Extract Variable、参数信息用。

## 进度

### 2026-12-23

- 认领。
- 新文件 `src/index/java_types.rs`：`Infer::of` 沿 tree-sitter 语法树推断表达式的类型。局部变量、参数、字段、方法调用（泛型按接收者和实参代入）、`new`、强制转换、三目、数组、`instanceof` 模式变量、`var`、for-each、lambda 参数和方法引用（`java.util.function` 有一张表，其他接口取唯一的抽象方法）、匿名类都认。入口：`receiver_type`、`expression_type`、`type_of`（带要补的 import）、`value_types`（补全用）、`accessed`（`getX()` → Kotlin 属性、record 的分量）、`around`（外层类）。
- `nav::definitions`：Java 接收者的类型已知时，只有那个类型的成员算；匿名类的成员只在那个匿名类里面算（`FileEntry::holding_member`）；Kotlin 的伴生对象成员、文件门面类（`is_facade`，认 `@file:JvmName`）能从 Java 到。
- `overloads`：Java 实参先用 `java_types` 定类型；`java_name` 把 Kotlin 参数类型对应到 Java 的；数组可以直接传给 vararg。`declared_with` 给出和一个声明写在一起的全部重载，Parameter Info 用它：以前 Ctrl+B 按实参筛选以后，Ctrl+P 也只剩一个重载。
- 补全、后缀模板、Type Info、Extract Variable、参数信息都接上。
- 对比材料：IntelliJ 的 platform/core-api、core-impl、java-psi-api 共 1248 个 Java 文件，33031 个名字。Ctrl+B 给出多个候选的从 5393 到 962，只有一个的从 15523 到 16049，找不到的从 12115 到 16020（抽查的大多是 JDK 和没取下来的类，以前跳到不相关的类）。整个跑一遍的时间从约 26 秒到 27–35 秒，最慢的一次约 65 毫秒。nowinandroid（全 Kotlin）一条没变。
- 坑：tree-sitter-java 解析不了 `Class<?> @NotNull ... classes`（带注解的 vararg），这样的方法选不出重载。
- 没做：Java 静态方法里、匿名类里不写 `x.` 时补全父类的成员；没有 src.zip 时 JDK 的类型；`var` 变量名上的 Type Info；在 Windows 上手动试。
