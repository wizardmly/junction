---
id: console-stderr-red
title: Run / Debug 控制台里程序的错误输出标红
features: Run 窗口、Debug Console
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/console-stderr-red
pr:
claimed: 2027-01-02
files: src/domain/run.rs, src/infra/gradle.rs, src/usecase/run_app.rs, src/usecase/inspect_code.rs, src/ui/run_service.rs, src/ui/debug_service.rs, src/ui/debug_view.rs
---

## 要做什么

IntelliJ 的 Run / Debug 控制台把 stderr 标红。Junction 把两路管道合成一路，全是普通颜色。

## 进度
