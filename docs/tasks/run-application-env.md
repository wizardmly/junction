---
id: run-application-env
title: "Application 运行配置加 Working directory 和 Environment variables"
features: 运行
status: done
owner: "Claude（项目线程）/ 替 Megan 干活"
branch: task/run-application-env
pr: 939
claimed: 2027-01-02
files: [src/domain/run.rs, src/infra/gradle_main.rs, src/ui/run_config_dialog.rs, src/ui/run_service.rs]
---

## 要做什么

IntelliJ 的 Application 配置能填工作目录和环境变量，Junction 现在固定用工程根目录、没有环境变量。照 IntelliJ 加两个字段，环境变量按它的 `A=1;B=2` 写法解析。

## 进度

- 2027-01-02：做完。`ApplicationTarget::{working_directory, environment}`；`domain::run::parse_env` 照 IntelliJ 的 `EnvVariables.parseFromText`（没有 `=` 的项是 `.env` 文件，这里忽略）；`infra::gradle_main` 在 init script 里设 `workingDir` 和 `environment(...)`；对话框加两个输入框。Xvfb 实测 Kotlin 工程：填 `app` 和 `GREETING=hi there;X=1` 后程序打印出对应值。
- 剩下：环境变量的表格弹窗、是否继承系统环境的开关、`.env` 文件。

