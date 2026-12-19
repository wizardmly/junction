---
id: goto-error-center-scroll
title: F2 / Shift+F2 照 IntelliJ 用 CENTER_DOWN / CENTER_UP 滚动
features: 代码编辑 / 导航到下一个问题
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/goto-error-center-scroll
pr: 684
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
- 输入框（vendor/gpui-base）：新增 `CaretScroll { MakeVisible, CenterUp, CenterDown, Center }` 和
  `InputBaseState::scroll_caret_on_layout(kind)`，`pending_center` 改存 `CaretScroll`；`apply_pending_center` 按
  `ScrollPositionCalculatorImpl.getVerticalOffset` 判断：`CenterDown` 在视图顶 < 三分之一位置（目标在三分之一线以下）时也滚，
  `CenterUp` 反之。`scroll_caret_to_center_on_layout(always)` 保留，转调新函数。单测 `test_center_up_and_down_scroll_past_the_third`。
- `FileEditor::go_to_problem`（goto_error.rs）：光标位置变了才动，`unfold_at` 展开盖住目标的折叠（IntelliJ 的
  `getCollapsedRegionAtOffset`），往后 `CenterDown`、往前 `CenterUp`。
- 没做：IntelliJ 滚动结束后再对问题结尾、开头各做一次 `MAKE_VISIBLE`（长问题跨屏时露出结尾），影响很小。
- Linux Xvfb 实测（perfproj 临时文件，第 10、30、45 行有语法错误）：从第 1 行 F2 到第 10 行不滚；再 F2 到第 30 行滚到三分之一处；
  Shift+F2 回第 10 行滚回顶部。
