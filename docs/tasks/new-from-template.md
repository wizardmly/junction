---
id: new-from-template
title: Project 窗口 New 菜单：Kotlin 类、Java 类、资源文件模板
features: [M1]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/new-from-template
pr: 877
claimed: 2026-12-30
files: [src/domain/new_file.rs, src/ui/new_file_dialog.rs, src/ui/file_menus.rs, src/ui/project_view.rs]
---

## 要做什么

Project 窗口的 New 现在只有 File / Directory。Android Studio 里常用的是：

- 源码目录：New › Kotlin Class/File（名字 + Class / File / Interface / … 列表，名字带 `.` 时建子包）、New › Java Class；
- `res` 下：Layout / Values / Drawable Resource File；
- Android 视图里 `res` 的类型节点（layout、values…）现在没有右键菜单。

模板照 IntelliJ 的 `fileTemplates/internal`。

## 进度

- 2026-12-30：做完。模板和校验在 `src/domain/new_file.rs`（`offered(dir)` 决定目录给哪些项，`new_file(kind, choice, name, dir)` 给出路径、内容、光标），对话框在 `src/ui/new_file_dialog.rs`，菜单是 `file_menus::new_menu`（右键和工具栏 + 共用），新文件用 `FileAction::OpenAt` 打开。Android 视图的 `res` / 类型节点在 `project_view.rs` 的 `real_items` 里映射到真实目录（main source set 优先），所以 Delete 等也会作用到这些目录（和 AS 一样弹确认）。Linux Xvfb 在 Jetchat 上建过 data class（带子包）和 layout。
  剩下：Activity / Fragment / Compose 模板、限定符选择、新文件的 git add 询问。
