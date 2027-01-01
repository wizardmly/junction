---
id: debug-test-console
title: "调试测试时 Debug 窗口 Console 显示测试输出"
features: 调试
status: done
owner: "Claude（项目线程）/ 替 Megan 干活"
branch: task/debug-test-console
pr: 937
claimed: 2027-01-01
files: [src/ui/test_service.rs, src/ui/debug_service.rs]
---

## 要做什么

Debug 一个测试时，Debug 窗口的 Console 只有 “Waiting for the test JVM…” 这类连接信息，测试打印的内容和失败堆栈要去 Run 窗口看。IntelliJ 的调试窗口里能看到测试的控制台输出。

## 进度

- 2027-01-01：做完。`TestRun::log` 按到达顺序记本次运行的全部控制台行（Gradle 的行、`TestEvent::Output`、失败堆栈，见 `test_service.rs` 的 `logged`）；`DebugService::follow_tests` 观察 `TestService`，把新增的行追加到会话的 `console`，用 `run.started` 和会话 `generation` 区分，别的运行的输出不会混进来。单元测试（`debug_tests`）和仪器测试（`debug_on_device`）都接上。
- 剩下：stdout / stderr 分颜色（Run 窗口和 Debug 窗口都还没有）。
