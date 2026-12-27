---
id: kotlin-lambda-arrow-indent
title: Kotlin 链式调用里 { x -> 后回车的缩进
features: 编辑器打字缩进
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/kotlin-lambda-arrow-indent
pr: 815
claimed: 2026-12-27
files: vendor/gpui-base/src/input/base/state.rs
---

## 要做什么

实测发现：链式调用换行后写 `.map { name ->` 按 Enter，lambda 体和 `.map` 对齐、`}` 缩到语句开头那一级；
Android Studio 里体比 `.map` 深一级，`}` 和 `.map` 对齐。

## 进度

- 2026-12-27：做完。`opens_block`（行尾是 `{` 或带 `{` 的 lambda 箭头）让语句起点停在链的这一行；
  `InputState::closed_chain_link` 认出链环节的 `}`：后面的 `.call` 不再多缩一级，直接回车回到链开头。
  vendor/gpui-base 不在 workspace 里，单测跑不了；在运行的程序里敲 filter / map / forEach / fold 链，保存的
  文件缩进和 AS 一致。
