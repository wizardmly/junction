---
id: new-project-wizard
title: New Project 向导（欢迎页和 File › New 新建 Android 项目）
features: [项目组件]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/new-project-wizard
pr:
claimed: 2026-12-31
files: src/domain/new_project.rs, src/usecase/create_project.rs, src/infra/project_template.rs, src/ui/new_project_dialog.rs, assets/gradle-wrapper/
---

## 要做什么

Android Studio 的欢迎页和 File › New 都有 New Project，Junction 现在完全没有，只能打开已有项目。

- 欢迎页按钮、File › New Project…、Find Action；
- 模板：Empty Activity（Compose）、No Activity；
- 表单：Name、Package name、Save location、Minimum SDK；
- 生成的项目带 Gradle wrapper（wrapper jar 随程序打包），生成后直接打开。

## 进度
