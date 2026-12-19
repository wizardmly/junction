---
id: nav-scroll-fresh-layout
title: 跳转后的滚动按当帧布局算，导航总滚到三分之一处（IntelliJ ScrollType.CENTER）
features: [M9]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/nav-scroll-fresh-layout
pr:
claimed: 2026-12-19
files: [src/ui/file_editor.rs, vendor/gpui-base/src/input/base/state.rs, vendor/gpui-base/src/input/base/element.rs, src/ui/workspace/navigation.rs, src/ui/workspace/session.rs]
---

## 要做什么

Ctrl+B 跳到已打开、但上次显示后编辑区变矮了（比如打开了 Find 窗口）的文件时，`FileEditor::center_line` 用的是上次显示时的 `input_bounds`，误判目标可见而不滚，光标落在视图外；新打开的文件目标会落在最底一行。改成像 IntelliJ 的 `runWhenLoaded` 那样在编辑区下一次布局时、用当帧的尺寸决定滚动。同时照 IntelliJ 的 `OpenFileDescriptor`（`ScrollType.CENTER`）让 Go to Declaration、Find Usages、Go to Line 等导航即使目标可见也滚到三分之一处；Back / Forward、Last Edit Location、会话恢复仍只在目标不可见时滚。

## 进度

### 2026-12-19

- 认领。
