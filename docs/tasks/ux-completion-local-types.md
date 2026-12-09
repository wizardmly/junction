---
id: ux-completion-local-types
title: 体验：代码补全里局部变量和参数右侧显示类型
features: 代码补全
status: claimed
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
