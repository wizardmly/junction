---
id: new-project-wizard
title: New Project 向导（欢迎页和 File › New 新建 Android 项目）
features: [项目组件]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/new-project-wizard
pr: 917
claimed: 2026-12-31
files: src/domain/new_project.rs, src/domain/new_project/, src/usecase/create_project.rs, src/infra/project_writer.rs, src/ui/new_project_dialog.rs, assets/gradle-wrapper/
---

## 要做什么

Android Studio 的欢迎页和 File › New 都有 New Project，Junction 现在完全没有，只能打开已有项目。

- 欢迎页按钮、File › New Project…、Find Action；
- 模板：Empty Activity（Compose）、No Activity；
- 表单：Name、Package name、Save location、Minimum SDK；
- 生成的项目带 Gradle wrapper（wrapper jar 随程序打包），生成后直接打开。

## 进度

- 2027-01-01：做完。
  - `domain::new_project`：`NewProject`、`Template`、名字 / 包名校验、`files()`（模板文本在 `new_project/templates.rs`）、端口 `ProjectWriter`。
  - `usecase::create_project`：`problem()`（校验 + 目录要空）、`create()`。
  - `infra::project_writer::DiskProjectWriter`：写文件和 wrapper，`gradlew` 加可执行位。
  - `ui::new_project_dialog`：两页向导；打开前先写一份编辑器会话，让项目停在 MainActivity.kt；`SyncService::sync_when_opened` 让新项目自动同步。
  - 版本号照 2026-12 的 compose-samples（Jetchat）：AGP 9.5.3、Kotlin 2.5.0、Compose BOM 2026.12.00、Gradle 9.6.0、compileSdk 37。升级时一起改 `templates.rs`、`new_project.rs` 顶部常量和 `gradle-wrapper.properties`。
  - 图标是自己画的简单矢量图（API 26 以下用 layer-list）。
  - 没验证：生成项目的 Gradle 构建（本环境访问不了 Google Maven，同步停在解析 AGP 插件，之前的 settings 和版本目录解析通过）；wrapper jar 没能对 Gradle 官网的校验和（下载域名被拦）；Windows / macOS 没实测。
  - 剩下：其他模板（Empty Views Activity、Navigation 等）、Language / Build configuration language 选择、New Module。
