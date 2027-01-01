---
id: debug-test-console
title: "调试测试时 Debug 窗口 Console 显示测试输出"
features: 调试
status: claimed
owner: "Claude（项目线程）/ 替 Megan 干活"
branch: task/debug-test-console
pr:
claimed: 2027-01-01
files: [src/ui/test_service.rs, src/ui/debug_service.rs]
---

## 要做什么

Debug 一个测试时，Debug 窗口的 Console 只有 “Waiting for the test JVM…” 这类连接信息，测试打印的内容和失败堆栈要去 Run 窗口看。IntelliJ 的调试窗口里能看到测试的控制台输出。

## 进度
