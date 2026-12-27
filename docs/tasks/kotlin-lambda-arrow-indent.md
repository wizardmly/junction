---
id: kotlin-lambda-arrow-indent
title: Kotlin 链式调用里 { x -> 后回车的缩进
features: 编辑器打字缩进
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/kotlin-lambda-arrow-indent
pr:
claimed: 2026-12-27
files: vendor/gpui-base/src/input/base/state.rs
---

## 要做什么

实测发现：链式调用换行后写 `.map { name ->` 按 Enter，lambda 体和 `.map` 对齐、`}` 缩到语句开头那一级；
Android Studio 里体比 `.map` 深一级，`}` 和 `.map` 对齐。

## 进度
