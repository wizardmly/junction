---
id: ux-file-structure-title
title: File Structure 弹窗标题显示文件名
features: [File Structure]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-file-structure-title
pr: 421
claimed: 2026-12-08
files: [src/ui/workspace/navigation.rs, src/ui/navigate.rs]
---

## 要做什么

IntelliJ 的 File Structure（Ctrl+F12）弹窗标题是当前文件名：`ViewStructureAction` 里 `popup.setTitle(virtualFile.getPresentableName())`。这里标题固定是 “File Structure”，看不出是哪个文件的结构。

## 进度

- 2026-12-08：`Workspace::file_structure` 用文件名做标题，改调 `pick_from_list_at`（标题参数改成 `impl Into<SharedString>`）。Linux 实测：在 UserDataRepository.kt 按 Ctrl+F12，标题是 “UserDataRepository.kt”。
- 剩下：IntelliJ 的 Kotlin 结构视图在成员后面显示参数类型和返回类型（`setThemeBrand(ThemeBrand): Unit`、`userData: Flow<UserData>`），这里只显示 property / method，要另开任务。
