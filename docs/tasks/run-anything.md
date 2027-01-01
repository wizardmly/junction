---
id: run-anything
title: Run Anything（双击 Ctrl）
features: 运行 › Run Anything
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/run-anything
pr: 925
claimed: 2027-01-01
files: src/domain/run_anything.rs, src/ui/run_anything.rs, src/ui/run_service.rs, src/ui/workspace/, src/infra/gradle_sync.rs, src/domain/sync.rs, src/settings.rs, src/ui/keymap.rs
---

## 要做什么

IntelliJ / Android Studio 的 Run Anything（双击 Ctrl，Run › Run Anything）：分组 Recent、Run Configurations、
Recent projects、Gradle Tasks（输入 `gradle ` 后补全任务），`?` 列出支持的命令，其他输入当作命令行在
Run 窗口里执行；按住 Shift 回车是 Debug。对照 `platform/execution-impl/.../actions/runAnything/` 和
`plugins/gradle/.../GradleRunAnythingProvider.kt`。

## 进度

- 2027-01-01：做完。`domain/run_anything.rs`（`Sources`、`groups`、`target`、`gradle_completions`、`task_choices`、`remember`，单测 6 个）、
  `ui/run_anything.rs`（弹窗）、`ui/workspace/run_anything.rs`（数据来源和执行）。`RunService::run_command_line` / `rerun`、
  `infra::gradle::run_command`。Gradle Sync 的 init 脚本多打一行 `JUNCTION_TASK <project> <name>`（只取任务名，不触发任务配置），
  记在 `SyncRecord.tasks`。最近命令按工程目录存在设置里（`run_anything_<root>=`）。
  快捷键 `control control`（IntelliJ 各 keymap 都是手势，Keymap 里 ij id 留空，免得被解绑）；编辑器里“双击 Ctrl 按住 + ↑/↓”
  不受影响（中间按过别的键，gpui 就不再发单独的 control）。
- 没做：执行上下文下拉（在某个模块 / 目录里执行）、IDE 动作分组、工具栏齿轮菜单里的入口（齿轮现在直接打开 Settings）。
- Linux Xvfb 实测：Jetchat 上双击 Ctrl、`git log --oneline -3`；一个 `application` 插件的小工程上 Sync 后补全并执行 `gradle run`、
  长命令的停止 / 重跑 / 被新命令替换、`?`、Recent、Shift+Backspace。Windows 未实测。
