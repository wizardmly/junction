---
id: run-application-env
title: "Application 运行配置加 Working directory 和 Environment variables"
features: 运行
status: claimed
owner: "Claude（项目线程）/ 替 Megan 干活"
branch: task/run-application-env
pr:
claimed: 2027-01-02
files: [src/domain/run.rs, src/infra/gradle_main.rs, src/ui/run_config_dialog.rs, src/ui/run_service.rs]
---

## 要做什么

IntelliJ 的 Application 配置能填工作目录和环境变量，Junction 现在固定用工程根目录、没有环境变量。照 IntelliJ 加两个字段，环境变量按它的 `A=1;B=2` 写法解析。

## 进度
