---
id: goto-error-center-scroll
title: F2 / Shift+F2 照 IntelliJ 用 CENTER_DOWN / CENTER_UP 滚动
features: 代码编辑 / 导航到下一个问题
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/goto-error-center-scroll
pr:
claimed: 2026-12-19
files:
  - vendor/gpui-base/src/input/base/state.rs
  - vendor/gpui-base/src/input/base/movement.rs
  - vendor/gpui-component/src/input/mod.rs
  - src/ui/file_editor/goto_error.rs
---

## 要做什么

IntelliJ 的 Next / Previous Highlighted Error（`GotoNextErrorHandler.navigateToError`）在光标移动时用
`ScrollType.CENTER_DOWN`（往后）/ `CENTER_UP`（往前）滚动：问题在视图三分之一线以下（往后）或以上（往前）时，
即使在视图内也滚到三分之一处；同时展开盖住目标位置的折叠。Junction 之前用的是 `MAKE_VISIBLE`，问题在视图内就不滚，
也不展开折叠。

## 进度

### 2026-12-19

- 认领。
