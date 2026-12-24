---
id: parameter-info-types
title: Parameter Info：泛型显示实际类型，Kotlin 里按 Kotlin 的写法显示 Java 方法的参数
features: 34. Parameter Info
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/parameter-info-types
pr:
claimed: 2026-12-24
files: src/index/parameter_types.rs, src/ui/file_editor/parameter_info.rs, src/domain/java_in_kotlin.rs
---

## 要做什么

`List<Book> books; books.add(` 的弹窗现在写 `E e`，IntelliJ 写 `Book e`（`MethodParameterInfoHandler` 用 `PsiSubstitutor`，Kotlin 用代入后的签名）。Kotlin 代码里调 Java 方法时现在照 Java 写（`Context context`），IntelliJ 写 `context: Context!`（测试数据 `useJavaFromLib`）。

类型来自：接收者、写出来的类型实参、已经写好的实参（测试数据 `SubstituteFromArguments*`）；推不出的保持原样。

## 进度

### 2026-12-24

- 认领。
