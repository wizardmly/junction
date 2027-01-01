---
id: run-main-gutter
title: Java / Kotlin 的 main 函数可以从 gutter 运行和调试
features: Run
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/run-main-gutter
pr:
claimed: 2027-01-01
files: [src/index/main_method.rs, src/infra/gradle_main.rs, src/domain/run.rs, src/domain/testing.rs, src/ui/run_service.rs, src/ui/run_config_dialog.rs, src/ui/debug_service.rs, src/ui/file_editor/test_marks.rs, docs/FEATURES.md]
---

## 要做什么

AS 在 JVM 模块的 `public static void main` / `fun main` 旁有运行图标，运行生成
Application 运行配置，经 Gradle 的 JavaExec 任务（`:core:Main.main()`）执行，可调试。
Junction 现在只有测试的图标。

## 进度
