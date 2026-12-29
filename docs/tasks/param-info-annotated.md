---
id: param-info-annotated
title: 带注解的构造参数在参数提示和补全里按 IntelliJ 显示
features: [M7]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/param-info-annotated
pr:
claimed: 2026-12-29
files: [src/domain/parameter_info.rs]
---

## 要做什么

`@param:DrawableRes val photo: Int?` 这样的参数（Jetchat 的 `ProfileScreenState`），参数提示原样带着 `@param:` 和 `val`；具名实参补全还会把名字认成 `@param`。IntelliJ 显示 `@DrawableRes photo: Int?`。

## 进度
