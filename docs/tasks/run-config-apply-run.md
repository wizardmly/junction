---
id: run-config-apply-run
title: Run/Debug Configurations 对话框的 Apply、Run 按钮和确定后选中配置
features: [M9]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/run-config-apply-run
pr: 896
claimed: 2026-12-31
files: src/ui/run_config_dialog.rs, src/ui/run_service.rs
---

## 要做什么

照 IntelliJ 的 `EditConfigurationsDialog`：按钮是 Run、OK、Cancel、Apply；OK / Apply 之后标题栏的运行配置换成对话框里选中的那个（`updateActiveConfigurationFromSelected`）。现在只有 OK / Cancel，确定后标题栏的选择不变。

## 进度

- 2026-12-31：`run_config_dialog::open` 的回调改成 `(选中的 (构建, 名称), 是否运行)`，`run_service` 里 `pick_configuration` 后按需 `run`。对话框记下已保存的 `applied`，`modified()` 决定 Apply 能否点。Linux Xvfb 实测（新建 Gradle 配置，Apply 后 Cancel，Run 启动 `:app:lint`）；Windows 需真机验证。
