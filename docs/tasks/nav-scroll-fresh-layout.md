---
id: nav-scroll-fresh-layout
title: 跳转后的滚动按当帧布局算，导航总滚到三分之一处（IntelliJ ScrollType.CENTER）
features: [M9]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/nav-scroll-fresh-layout
pr: 679
claimed: 2026-12-19
files: [src/ui/file_editor.rs, vendor/gpui-base/src/input/base/state.rs, vendor/gpui-base/src/input/base/element.rs, src/ui/workspace/navigation.rs, src/ui/workspace/session.rs]
---

## 要做什么

Ctrl+B 跳到已打开、但上次显示后编辑区变矮了（比如打开了 Find 窗口）的文件时，`FileEditor::center_line` 用的是上次显示时的 `input_bounds`，误判目标可见而不滚，光标落在视图外；新打开的文件目标会落在最底一行。改成像 IntelliJ 的 `runWhenLoaded` 那样在编辑区下一次布局时、用当帧的尺寸决定滚动。同时照 IntelliJ 的 `OpenFileDescriptor`（`ScrollType.CENTER`）让 Go to Declaration、Find Usages、Go to Line 等导航即使目标可见也滚到三分之一处；Back / Forward、Last Edit Location、会话恢复仍只在目标不可见时滚。

## 进度

### 2026-12-19

- 认领。
- 做完。
  - vendor `InputBaseState`：新字段 `pending_center: Option<bool>`，`scroll_caret_to_center_on_layout(always)` 只记下要滚，`element.rs` 的 prepaint 在算可见范围前调 `apply_pending_center(line_height, bounds 高度)` 按当帧尺寸设 `deferred_scroll_offset`（`always` 为 false 时光标在视图里、且离边缘不少于滚动边距行就不滚）。`scroll_caret_to_center` 和它共用 `caret_center_top`（三分之一处 / 太矮时正中）。
  - `FileEditor::go_to`（`MAKE_VISIBLE`）和新加的 `navigate_to`（`CENTER`）都改用它，删掉了按上次 `input_bounds` 判断的 `center_line` 和 `on_next_frame` 重试（gpui 的 `on_next_frame` 回调在那一帧绘制之前跑，拿到的还是旧尺寸）。
  - 工作区：`open_at` 走 `navigate_to`；新加 `reopen_at` 走 `go_to`，给 Back / Forward、Last / Next Edit Location、会话恢复和调试暂停用；Go to Line 走 `navigate_to`。`DebugServiceEvent::Navigate` 多了 `center`（暂停在顶层帧为 false，选非顶层帧和 View Source 为 true，照 `ExecutionPointHighlighter`）。
  - 测试：vendor `test_navigation_scroll_waits_for_the_layout`（vendor 不在 workspace 里，要在 `vendor/gpui-base` 下 `cargo test --offline --lib` 跑）。
  - 测过：`cargo test` 1131 通过，release 构建 11 个警告（和 master 一样）；Linux Xvfb 在 nowinandroid 实测开着 Find 窗口 Ctrl+B 跳进已打开的文件、跳进新打开的文件、Ctrl+G 到可见行，目标都在约三分之一处，Back 回去不乱滚。
  - 没做：F2 的 `CENTER_UP` / `CENTER_DOWN`；滚动位置扣除置顶行高度（IntelliJ `ScrollingModelImpl.scrollTo` 会扣）；导航到折叠区里的行时展开那一行（`OpenFileDescriptor.unfoldCurrentLine`）。
