---
id: new-module-wizard
title: New Module 向导（File › New › New Module… 新建库模块）
features: [项目组件]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/new-module-wizard
pr: 920
claimed: 2027-01-01
files: src/domain/new_module.rs, src/domain/new_module/, src/usecase/create_module.rs, src/ui/new_module_dialog.rs
---

## 要做什么

Android Studio 有 File › New › New Module…，Junction 现在只能手写模块。

- 模板：Android Library、Java or Kotlin Library；
- 表单：Module name（支持 `:core:data` 这种路径）、Package name、Minimum SDK（Android）、Class name（Java / Kotlin 库）；
- 生成模块文件，改 settings、根 build 脚本和版本目录，完成后同步。

## 进度

- 2027-01-01 做完。`domain::new_module`（`files()` 产出模块文件和改过的 settings / 根脚本 / 版本目录；版本目录的增补复用 `catalog_migration` 的 `library` / `plugin`），`usecase::create_module`，`ui::new_module_dialog`，`Workspace::new_module`。
- 版本跟项目走：同族插件已有的 `version.ref`（如 `androidGradlePlugin`）直接复用；没有版本目录时用 `id(...)` 和坐标字符串；根脚本用 `buildscript` classpath 时只写 `id(...)`。
- Linux 实测：Find Action、项目树菜单、两种模板生成和打开。Gradle 构建没跑过（本环境连不到 Google Maven）。
- 走查时发现、没改：任何让构建文件变多的改动会触发两次自动同步（第一次 `SyncService::files_changed` 拿到的是还没列出新文件的旧清单，第二次新清单算出不同的 stamp，排队再跑一遍）。
