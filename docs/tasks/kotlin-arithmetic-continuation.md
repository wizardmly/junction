---
id: kotlin-arithmetic-continuation
title: Kotlin 算术运算续行缩两级（Reformat 和回车）
features: 代码格式化
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/kotlin-arithmetic-continuation
pr: 828
claimed: 2026-12-27
files: src/domain/reformat.rs, vendor/gpui-base/src/input/base/state.rs
---

## 要做什么

Kotlin 里 `"a" +` 之后的行现在只缩一级。IntelliJ 的缩进规则 “Binary expressions” 对 `+` `-` 和 `&&` 一样用续行缩进（官方风格不改它，默认 8）；IntelliJ 自己用它格式化的源码里 `+` 续行也是 +8。Reformat Code 和回车一起改。

## 进度

- 2026-12-27：做完。`domain/reformat.rs` 里 Kotlin 的 `Reason::Operator` 和 `Reason::Binary` 缩进相同、互相对齐；编辑器的 `ends_with_binary` 认算术运算符，回车缩两级。Xvfb 实测回车和 Reformat 一致。
