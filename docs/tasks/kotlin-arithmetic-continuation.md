---
id: kotlin-arithmetic-continuation
title: Kotlin 算术运算续行缩两级（Reformat 和回车）
features: 代码格式化
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/kotlin-arithmetic-continuation
pr:
claimed: 2026-12-27
files: src/domain/reformat.rs, vendor/gpui-base/src/input/base/state.rs
---

## 要做什么

Kotlin 里 `"a" +` 之后的行现在只缩一级。IntelliJ 的缩进规则 “Binary expressions” 对 `+` `-` 和 `&&` 一样用续行缩进（官方风格不改它，默认 8）；IntelliJ 自己用它格式化的源码里 `+` 续行也是 +8。Reformat Code 和回车一起改。

## 进度
