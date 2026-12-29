---
id: rename-view-ids
title: 重命名 View id（R.id / @+id / ViewBinding 字段）
features: [M7]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/rename-view-ids
pr: 870
claimed: 2026-12-29
files: [src/index/resource_rename.rs, src/index/view_binding.rs, src/index/service.rs, src/ui/workspace/files.rs]
---

## 要做什么

`@+id/x`、`R.id.x`、`binding.x` 上 Shift+F6 现在提示“还不支持”。照 Android Studio：各布局里的声明和引用、`constraint_referenced_ids`、代码里的 `R.id.x` 和 ViewBinding 字段一起改。

## 进度

- 2026-12-29：做完。
  - `resource_rename` 支持 `id`，搜索里加上 `constraint_referenced_ids`。
  - `CodeIndex::rename_target` 认得 `binding.x`（`view_at`，和 Find Usages 共用）；`binding_field_rename` 给出 ViewBinding 字段的新旧名和位置，作为 `Also` 一起改。
  - 虚拟屏实测：`binding.titleText` 上改成 `page_title`，布局、`R.id`、字段都改了。
  - 剩下：对话框列表里显示 ViewBinding 字段的用法。
