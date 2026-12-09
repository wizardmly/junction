---
id: perf-idle-blink-cursors
title: 空闲时没有焦点的输入框光标仍在闪烁，整窗每秒重绘两次
features: [性能]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/perf-idle-blink-cursors
pr: 427
claimed: 2026-12-08
files: [vendor/gpui-base/src/input/base/state.rs, vendor/gpui-base/src/input/base/blink_cursor.rs]
---

## 要做什么

在 nowinandroid 上打开程序什么都不做，进程仍占约 35–40% CPU（Xvfb + llvmpipe 软件渲染）。gdb 统计：空闲时每秒画约 2 帧，每帧 `Workspace::render` 整窗重建；断在 `BlinkCursor::blink` 上看到 8 个不同的光标同时在闪，而同一时刻最多只有一个输入框有焦点。原因：`InputState::focus()` 会直接 `start` 闪烁，如果焦点随后又被别处拿走（同一轮里别的元素抢了焦点、输入框没有渲染出来），这个输入框从没真正得到焦点，也就不会收到 blur，闪烁循环一直跑下去，每 500ms 通知一次，带着整个窗口重绘。

## 进度

- 2026-12-08：`InputState` 原来用 `cx.observe(&blink_cursor, …notify)` 跟着光标重画，改成 `observe_in`：输入框有焦点（或它的右键菜单开着）才 `notify`，否则 `BlinkCursor::stop()` 停掉这个循环（新加 `BlinkCursor::is_blinking`，`stop` 之后 epoch 归零，不会再进来）。真正得到焦点时 `on_focus` 照常 `start`，失焦照常 `stop`，所以只影响没拿到焦点却在闪的输入框。nowinandroid 实测（Linux 容器，Xvfb + llvmpipe 软件渲染，打开 NiaAppState.kt）：修之前 gdb 看到 8 个光标同时在闪，空闲每 10 秒 166–401 个 CPU tick（17–40%）；修之后焦点在 Project 窗口时 0 个光标在闪、每 10 秒 6 tick（约 0.6%），焦点在编辑器时只有编辑器的光标在闪、每 10 秒 171 tick（只剩光标闪烁的两帧，软件渲染下一帧贵；真机 GPU 下小得多）。编辑器和 Go to File 输入框的光标照常闪烁。`cargo test` 913 个通过；vendor 的 gpui-base 不在 workspace 里，它自己的测试这里跑不了。
- 没做：顺带看到 `ResizablePanel` 每次 prepaint 都无条件 `notify` 它的 `ResizableState`（绘制中 notify 不会安排新帧，没有观察到额外的帧，先不动）；编辑器有焦点时光标每闪一次仍整窗重建一遍（gpui 的工作方式，要靠给更多子视图加 `cached` 来省）。
