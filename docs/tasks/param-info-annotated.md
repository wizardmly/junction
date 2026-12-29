---
id: param-info-annotated
title: 带注解的构造参数在参数提示和补全里按 IntelliJ 显示
features: [M7]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/param-info-annotated
pr: 854
claimed: 2026-12-29
files: [src/domain/parameter_info.rs]
---

## 要做什么

`@param:DrawableRes val photo: Int?` 这样的参数（Jetchat 的 `ProfileScreenState`），参数提示原样带着 `@param:` 和 `val`；具名实参补全还会把名字认成 `@param`。IntelliJ 显示 `@DrawableRes photo: Int?`。

## 进度

2026-12-29：完成。
- `domain::parameter_info::parameters` 去掉注解后面的 `val` / `var` / 可见性和注解的 `@param:` 这类目标；`unannotated` 让按名字、vararg、默认值的判断跳过注解。
- Jetchat 里 Xvfb 实测：参数提示显示 `@DrawableRes photo: Int?`，具名实参补全给 `photo =`（之前是 `@param =`）。
