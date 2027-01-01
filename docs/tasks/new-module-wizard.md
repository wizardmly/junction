---
id: new-module-wizard
title: New Module 向导（File › New › New Module… 新建库模块）
features: [项目组件]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/new-module-wizard
pr:
claimed: 2027-01-01
files: src/domain/new_module.rs, src/usecase/create_module.rs, src/ui/new_module_dialog.rs
---

## 要做什么

Android Studio 有 File › New › New Module…，Junction 现在只能手写模块。

- 模板：Android Library、Java or Kotlin Library；
- 表单：Module name（支持 `:core:data` 这种路径）、Package name、Minimum SDK（Android）、Class name（Java / Kotlin 库）；
- 生成模块文件，改 settings、根 build 脚本和版本目录，完成后同步。

## 进度
