---
id: parameter-info-types
title: Parameter Info：泛型显示实际类型，Kotlin 里按 Kotlin 的写法显示 Java 方法的参数
features: 34. Parameter Info
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/parameter-info-types
pr: 748
claimed: 2026-12-24
files: src/index/parameter_types.rs, src/ui/file_editor/parameter_info.rs, src/domain/java_in_kotlin.rs
---

## 要做什么

`List<Book> books; books.add(` 的弹窗现在写 `E e`，IntelliJ 写 `Book e`（`MethodParameterInfoHandler` 用 `PsiSubstitutor`，Kotlin 用代入后的签名）。Kotlin 代码里调 Java 方法时现在照 Java 写（`Context context`），IntelliJ 写 `context: Context!`（测试数据 `useJavaFromLib`）。

类型来自：接收者、写出来的类型实参、已经写好的实参（测试数据 `SubstituteFromArguments*`）；推不出的保持原样。

## 进度

### 2026-12-24

- 认领。
- `parameter_types::Declared::read` 读声明的类型形参（自己的、所在类的、扩展接收者），`Call::read` 读这次调用的接收者类型、类型实参、实参类型，`Declared::shown` 代入。选重载、灰显、文档注释仍用声明里的原文，只有显示用代入后的。
- 输入时在后台重算（`show_parameter_types`），一次平均 0.7 ms。
- `java_in_kotlin::parameter` 把 Java 参数写成 Kotlin 的样子。
- `parameter_info::call_around`：光标在字符串里时按字符串开头算，Kotlin 模板 `${f(|)}` 里先看模板里的调用；`call_at` / `call_from` 不变（命名实参补全还用它们）。
- 顺带修的类型推断：`map<A, B>(…)`、`let<T, R>` 等写出类型实参时以写出的为准（`kotlin_types::library_result`）。
- 坑：接收者和实参给出的类型不一致时（`Flow<Success>.stateIn(…, Loading)`）不代入；`?`（推不出）不能当类型显示。
- 没做：期望类型（`val x: List<Book> = listOf(`、`foo(mapOf(`）、公共父类型、Java 调 Kotlin 时写成 Java 的样子。
