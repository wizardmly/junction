---
id: ux-hierarchy-namesakes
title: Type / Method Hierarchy 把同名类混在一起
features: 第 11 节
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-hierarchy-namesakes
pr:
claimed: 2026-12-26
files: src/index/hierarchy.rs, src/index/service.rs, src/ui/hierarchy_view.rs, src/ui/debug_service.rs, src/ui/workspace/files.rs
---

## 要做什么

层级视图按简单名走父子类型：嵌套的 `Factory`、`Callback` 等同名类型会混在同一棵树里。IntelliJ 按实际声明走。

## 进度
