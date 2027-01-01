---
id: debug-console-output
title: 调试 main 时程序输出进 Debug 窗口的 Console
features: Debugger
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/debug-console-output
pr:
claimed: 2027-01-01
files: [src/ui/debug_service.rs, src/ui/debug_view.rs, src/ui/run_service.rs, docs/FEATURES.md]
---

## 要做什么

IntelliJ 调试时程序输出在 Debug 窗口的 Console，会话开始时显示 Console，断点停下时
切到 Threads & Variables（`DebuggerSessionTabBase` 的 `initContentAttraction`）。
Junction 的输出在 Run 窗口，Debug 的 Console 只有连接信息。

## 进度
