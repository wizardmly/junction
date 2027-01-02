---
id: console-stderr-red
title: Run / Debug 控制台里程序的错误输出标红
features: Run 窗口、Debug Console
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/console-stderr-red
pr: 946
claimed: 2027-01-02
files: src/domain/run.rs, src/infra/gradle.rs, src/usecase/run_app.rs, src/usecase/inspect_code.rs, src/ui/run_service.rs, src/ui/debug_service.rs, src/ui/debug_view.rs
---

## 要做什么

IntelliJ 的 Run / Debug 控制台把 stderr 标红。Junction 把两路管道合成一路，全是普通颜色。

## 进度

- 2027-01-02：`domain::run::Printed`（`FnMut(&str, bool)`，第二个参数是否 stderr）用在 `TaskRunner::run_tasks` / `run_program`；`infra/gradle.rs` 两路管道带标记。Run 控制台里 stderr 行是 `ConsoleLine::Error`；Debug Console 用 `DebugRun::console_errors` 记红色行号。Build 窗口、Sync 照旧不分。单测 1671 通过，Linux Xvfb 实测 Run 和 Debug 一个往 `System.err` 打印的 Kotlin `main`。
  - 剩下（未做）：测试时 Debug Console 里的 stderr 没标红（`TestRun::log` 不带标记）。
