---
id: perf-idle-blink-cursors
title: 空闲时没有焦点的输入框光标仍在闪烁，整窗每秒重绘两次
features: [性能]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/perf-idle-blink-cursors
pr:
claimed: 2026-12-08
files: [vendor/gpui-base/src/input/base/state.rs, vendor/gpui-base/src/input/base/blink_cursor.rs]
---

## 要做什么

在 nowinandroid 上打开程序什么都不做，进程仍占约 35–40% CPU（Xvfb + llvmpipe 软件渲染）。gdb 统计：空闲时每秒画约 2 帧，每帧 `Workspace::render` 整窗重建；断在 `BlinkCursor::blink` 上看到 8 个不同的光标同时在闪，而同一时刻最多只有一个输入框有焦点。原因：`InputState::focus()` 会直接 `start` 闪烁，如果焦点随后又被别处拿走（同一轮里别的元素抢了焦点、输入框没有渲染出来），这个输入框从没真正得到焦点，也就不会收到 blur，闪烁循环一直跑下去，每 500ms 通知一次，带着整个窗口重绘。

## 进度
