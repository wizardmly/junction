---
id: test-stderr-red
title: 调试单元测试时错误输出和失败堆栈标红
features: Debug Console、单元测试
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/test-stderr-red
pr: 949
claimed: 2027-01-02
files: src/ui/test_service.rs, src/ui/debug_service.rs, docs/FEATURES.md
---

## 要做什么

Debug 单元测试时，Debug Console 里测试打到 stderr 的行和失败堆栈没有标红（IntelliJ 标红；Run 工具窗口的测试控制台已经是红的）。

## 进度

- 2027-01-02：`TestRun::log` 改成 `(行, 是否标红)`：测试的 stderr 和失败堆栈为红色；`DebugService::follow_tests` 记进 `console_errors`。单测 1672 通过，Linux Xvfb 实测 Debug 一个往 `System.err` 打印并断言失败的单元测试。
  - 没做：Gradle 自己打到 stderr 的行（如编译错误）在测试的 Debug Console 里仍不分颜色（`TestRunner::run_tests` 的行回调不带 stderr 标记）。
