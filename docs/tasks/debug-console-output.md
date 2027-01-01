---
id: debug-console-output
title: 调试 main 时程序输出进 Debug 窗口的 Console
features: Debugger
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/debug-console-output
pr: 933
claimed: 2027-01-01
files: [src/ui/debug_service.rs, src/ui/debug_view.rs, src/ui/run_service.rs, docs/FEATURES.md]
---

## 要做什么

IntelliJ 调试时程序输出在 Debug 窗口的 Console，会话开始时显示 Console，断点停下时
切到 Threads & Variables（`DebuggerSessionTabBase` 的 `initContentAttraction`）。
Junction 的输出在 Run 窗口，Debug 的 Console 只有连接信息。

## 进度

- 2027-01-01：做完。
  - `DebugService::follow_output`：观察 `RunService`，把这次运行（`run_token`）的控制台行复制进会话的 Console；Debug 时不再弹出 Run 窗口。
  - `DebugView::follow_session`：新会话显示 Console，变成暂停时切到 Threads & Variables（`DebugRun::session` 区分会话）。
  - 顺手修：gutter 弹窗标的 Debug 快捷键 Ctrl+Shift+F9 按了没反应（默认 keymap 里 `DebugClass` 没有快捷键，Ctrl+Shift+F9 是 Recompile），改为显示当前 keymap 的。
  - 剩下（没建任务）：测试调试时的测试输出、stderr 红色。
