---
id: run-main-gutter
title: Java / Kotlin 的 main 函数可以从 gutter 运行和调试
features: Run
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/run-main-gutter
pr: 932
claimed: 2027-01-01
files: [src/index/main_method.rs, src/infra/gradle_main.rs, src/domain/run.rs, src/domain/testing.rs, src/ui/run_service.rs, src/ui/run_config_dialog.rs, src/ui/debug_service.rs, src/ui/file_editor/test_marks.rs, docs/FEATURES.md]
---

## 要做什么

AS 在 JVM 模块的 `public static void main` / `fun main` 旁有运行图标，运行生成
Application 运行配置，经 Gradle 的 JavaExec 任务（`:core:Main.main()`）执行，可调试。
Junction 现在只有测试的图标。

## 进度

- 2027-01-01：做完。
  - `domain/jvm_main.rs` 的 `find_mains(file, text)` 按 token 找 main（复用 `testing::tokens`），返回 `MainMark { line, end, class（JVM 名）, of_class }`。
  - `domain/run.rs`：`ApplicationTarget`、`RunConfiguration::application` / `temporary`、`add_temporary`（上限 5）。临时配置不算“保存过配置”，所以不会顶掉按 application 模块自动生成的 Android App 配置。
  - `infra/gradle_main.rs` 生成 init script（值写进脚本里，不走命令行，避免 Windows 批处理的引号问题）；`usecase/run_app::run_application`。
  - `RunService::run_main` / `run_application`；调试走 `RunEvent::AttachJvm` → `DebugService::attach_jvm`。
  - gutter：`file_editor/test_marks.rs` 的 `RunMark`（测试或 main），模块类型来自 Gradle Sync（`update_jvm_module`）；编辑器发 `FileEditorEvent::RunMain`。
  - 顺手修了：gutter 运行弹窗的点击会穿到下面的编辑器（加 `occlude`）。
  - 剩下（没建任务）：Environment variables / Working directory 字段、调试时输出进 Debug 的 Console、Java 25 实例 `main`。
