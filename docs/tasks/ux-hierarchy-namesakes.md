---
id: ux-hierarchy-namesakes
title: Type / Method Hierarchy 把同名类混在一起
features: 第 11 节
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-hierarchy-namesakes
pr: 792
claimed: 2026-12-26
files: src/index/hierarchy.rs, src/index/service.rs, src/ui/hierarchy_view.rs, src/ui/debug_service.rs, src/ui/workspace/files.rs
---

## 要做什么

层级视图按简单名走父子类型：嵌套的 `Factory`、`Callback` 等同名类型会混在同一棵树里。IntelliJ 按实际声明走。

## 进度

- 2026-12-26：做完。`hierarchy::declaration_at` 定出光标指的声明（本行声明 → Go to Declaration → 外层类）；`type_hierarchy` / `method_hierarchy` 多收一个 `at: Option<At>`，走树用 `Scopes`（`subtype_tree`、`supertype_tree`、`superclass`、`member_in`），`seen` 按（文件, 行）记。Xvfb 实测 Type Hierarchy。
