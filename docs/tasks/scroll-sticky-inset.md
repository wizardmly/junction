---
id: scroll-sticky-inset
title: 滚动到光标时扣除置顶行（Sticky Lines）的高度，照 IntelliJ 的 stickyPanelAdjust
features: [M9]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/scroll-sticky-inset
pr: 681
claimed: 2026-12-19
files: [src/ui/file_editor/sticky_lines.rs, vendor/gpui-base/src/input/base/state.rs, vendor/gpui-base/src/input/base/movement.rs, vendor/gpui-base/src/input/base/element.rs]
---

## 要做什么

IntelliJ 的 `ScrollingModelImpl.scrollToCaret` 先调 `stickyPanelAdjust`：把置顶行面板的高度从视图里扣掉、目标往上挪同样的高度，所以方向键把光标移到置顶行下面时会滚出来，导航的三分之一处也按剩下的视图算。Junction 的光标可以钻到置顶行下面看不见，导航后目标也偏上。

## 进度

### 2026-12-19

- 认领。
- 做完。
  - vendor `InputBaseState`：新字段 `top_inset` 和 `set_top_inset`（不 notify）。用到它的地方：`scroll_to_with_padding`（方向键、点击等移动光标后把光标滚进视图，结果放进 `deferred_scroll_offset`，会盖掉 `layout_cursors` 的结果，所以两处都要加）、`element.rs` 的 `layout_cursors` 往上滚的判断、`apply_pending_center` 的可见判断、`caret_center_top`（视图高度减去 inset 后算三分之一处，再往上挪 inset，同 IntelliJ 把 viewRect 变矮、目标上移）。都只影响往上的边，限制在视图高度一半以内。
  - `FileEditor::render_sticky_lines` 每帧把固定行面板的高度（行高 × 行数，不含上方 padding）交给 `set_top_inset`，没有面板时为 0；和 IntelliJ 一样用滚动前的面板高度。原来的绘制挪到 `sticky_panel`。
  - 测试：vendor `test_top_inset_keeps_the_caret_out_from_under_it`。vendor 测试在 `vendor/gpui-base` 下 `cargo test --offline --lib` 跑，master 上本来就有 8 个失败（alt 拖动、多光标 alt 点击、soft wrap 的 Shift+End、toast），和这次无关。
  - 测过：`cargo test` 1131 通过，release 构建 11 个警告（和 master 一样）；Linux Xvfb 实测见 FEATURES.md 的 Sticky Lines 一行。
