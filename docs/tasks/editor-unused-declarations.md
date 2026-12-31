---
id: editor-unused-declarations
title: "没用到的局部变量、private 成员像 AS 一样置灰"
features: [M7]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/editor-unused-declarations
pr:
claimed: 2026-12-31
files: [src/index/unused_declarations.rs, src/index/mod.rs, src/ui/file_editor/unused_imports.rs, src/ui/file_editor/fixes.rs, src/ui/file_editor/hover_fix.rs, src/domain/diagnostics.rs]
---

## 要做什么

AS 里 Kotlin / Java 中没用到的局部变量、private 函数 / 属性 / 字段 / 方法的名字置灰，算警告，悬停说明原因。
只做文件内看得全、不会误报的：带注解的（`@Preview`、`@Inject` 等）都不算。

## 进度
