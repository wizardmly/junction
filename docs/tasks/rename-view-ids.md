---
id: rename-view-ids
title: 重命名 View id（R.id / @+id / ViewBinding 字段）
features: [M7]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/rename-view-ids
pr:
claimed: 2026-12-29
files: [src/index/resource_rename.rs, src/index/view_binding.rs, src/index/service.rs, src/ui/workspace/files.rs]
---

## 要做什么

`@+id/x`、`R.id.x`、`binding.x` 上 Shift+F6 现在提示“还不支持”。照 Android Studio：各布局里的声明和引用、`constraint_referenced_ids`、代码里的 `R.id.x` 和 ViewBinding 字段一起改。

## 进度
