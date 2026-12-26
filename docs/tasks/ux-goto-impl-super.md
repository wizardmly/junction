---
id: ux-goto-impl-super
title: 实现 / 父方法按参数类型区分重载
features: 第 11 节
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-goto-impl-super
pr: 777
claimed: 2026-12-26
files: src/index/hierarchy.rs, src/domain/overrides.rs
---

## 要做什么

gutter 的 I↓ / O↓ / I↑ / O↑、Go to Implementation、Go to Super Method 以前只按方法名配对，重载方法会认错。

## 进度

- 2026-12-26：做完。`hierarchy.rs` 的 `Scopes::overrides` / `read_signature` 读两边的参数类型，`domain::overrides::may_override` 比较（个数相同；Java / Kotlin 的装箱、数组、可变集合算同一个类；泛型参数、类型别名、函数类型算任意）。
- 剩下（没做，另建任务）：经 `typealias` 或 `import a.B as C` 写的父类型认不出；不带名字的 `companion object : X` 的父类型没索引；fun interface 的 lambda 没列为实现。
