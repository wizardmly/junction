---
id: copy-reference-overloads
title: Copy Reference：Java 重载方法带参数类型（IntelliJ 的 `pkg.Cls#m(int, java.lang.String)`）
features: "编辑器：Copy Reference"
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/copy-reference-overloads
pr: 672
claimed: 2026-12-19
files:
  - src/index/reference.rs
---

## 要做什么

FEATURES.md 的 Copy Reference 一行记着“和 IntelliJ 不同：重载方法不带参数类型”。IntelliJ `JavaQualifiedNameProvider.getQualifiedName`：方法 `MethodSignatureUtil.hasOverloads` 时在 `pkg.Cls#name` 后面加 `getParameterString`：`(` + 各参数 `PsiType.getCanonicalText()` 用 `", "` 连起来 + `)`，例如 `a.b.Main#run(int, java.lang.String)`、`(java.util.List<java.lang.String>)`、`(int[])`、`(java.lang.String...)`。

这次只做 Java；Kotlin 函数在 IntelliJ 里走 light class 的 Java 签名（`Int` → `int`、`String` → `java.lang.String`），另开任务。

## 进度

### 2026-12-19

- 认领。
- `src/index/reference.rs`：`qualified_name_at` 对 Java 的 `method_declaration` / `constructor_declaration`，`java_overloaded`（同一个类体里同名的方法 / 构造函数多于一个）时接上 `JavaTypes::parameter_string`。
- `JavaTypes`：收集单类型 import、本文件所有类（嵌套类按 `pkg.Outer.Inner`）、有没有 `import x.*;`；`canonical` 处理 `type_identifier`、`scoped_type_identifier`（包开头的 `java.io.File` 原样）、`generic_type`（实参间 `,`，同 `PsiNameHelper.appendTypeArgs` 的 canonical）、`array_type`、`wildcard`、`annotated_type`、`spread_parameter`（`...`）、名字后的 `[]`；方法和外层类的类型参数原样。
- 测试 `an_overloaded_java_method_gets_its_canonical_parameter_types`。Xvfb 实测：声明上复制得 `demo.Over#run(java.util.List<java.lang.String>)`，调用 `run(1, "a")` 上复制得 `demo.Over#run(int, java.lang.String)`。
- 没做：Kotlin 重载函数（light class 签名，`Int` → `int`、`String?` → `java.lang.String`、`List<Int>` → `java.util.List<java.lang.Integer>`），另开任务；`import x.*;` 时不查索引，认不出的类名保持简单名。
