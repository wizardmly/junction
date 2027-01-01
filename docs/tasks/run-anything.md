---
id: run-anything
title: Run Anything（双击 Ctrl）
features: 运行 › Run Anything
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/run-anything
pr:
claimed: 2027-01-01
files: src/domain/run_anything.rs, src/ui/run_anything.rs, src/ui/run_service.rs, src/ui/workspace/, src/infra/gradle_sync.rs, src/domain/sync.rs, src/settings.rs, src/ui/keymap.rs
---

## 要做什么

IntelliJ / Android Studio 的 Run Anything（双击 Ctrl，Run › Run Anything）：分组 Recent、Run Configurations、
Recent projects、Gradle Tasks（输入 `gradle ` 后补全任务），`?` 列出支持的命令，其他输入当作命令行在
Run 窗口里执行；按住 Shift 回车是 Debug。对照 `platform/execution-impl/.../actions/runAnything/` 和
`plugins/gradle/.../GradleRunAnythingProvider.kt`。

## 进度
