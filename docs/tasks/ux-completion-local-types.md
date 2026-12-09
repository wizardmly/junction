---
id: ux-completion-local-types
title: 体验：代码补全里局部变量和参数右侧显示类型
features: 代码补全
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-completion-local-types
pr: 459
claimed: 2026-12-09
files: src/index/locals.rs, src/infra/index_code_model.rs
---

## 要做什么

AS 的补全列表里，局部变量和参数右侧写它的类型（`KotlinLookupElementFactory` / `VariableLookupItem` 的 type text）。
Junction 现在局部变量和参数右侧是空的（ux-completion-signatures-more 剩下的部分）。

- 写了类型的（`val x: Foo`、参数 `x: Foo`、Java 的 `Foo x`）直接用写的类型；
- 没写类型的按初始化表达式能直接看出来的推：字面量（String、Int、Long、Double、Float、Boolean、Char）、构造调用（Kotlin `Foo(…)`，Java `new Foo<>(…)`）；
- 其它推不出来的先留空，记到进度里。

## 进度

- 2026-12-09：做完。
  - `index::locals::Visible` 加 `ty`；`visible` 对 Kotlin / Java 先取 `declared_type`（Kotlin 绑定节点下的 `user_type` / `nullable_type` / `function_type` 等，Java 的 `type` 字段，`variable_declarator` 取父节点的；Java 的 `var` 不算），没有就 `initializer`（Java 的 `value` 字段，Kotlin `property_declaration` 里 `=` 后面的表达式，`by` 委托没有）再 `plain_type`：字面量、大写开头的调用（带 `type_arguments`）、`as` / Java cast、`new Foo<>()`（去掉 `<>`）。`squeeze` 把跨行的类型合成一行。
  - `infra::index_code_model` 的 `locals` 把它填进 `Candidate::type_text`。
  - 测试 `locals_and_parameters_show_their_types`（Kotlin、Java 各一段）。
  - 没做：普通函数调用（`rememberNavigationState(…)`）、`by remember { … }`、`for` 循环变量、lambda 的 `it` 的类型，要真正的类型推断（`types::type_of` 需要 UI 层的 class 查找，补全模型里拿不到）。
  - 顺带看到：当前文件里别的类的成员（`NiaAppState.navigationState`）也出现在函数体里的补全列表里，AS 不会列，下一轮可以看。
