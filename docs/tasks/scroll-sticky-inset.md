---
id: scroll-sticky-inset
title: 滚动到光标时扣除置顶行（Sticky Lines）的高度，照 IntelliJ 的 stickyPanelAdjust
features: [M9]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/scroll-sticky-inset
pr:
claimed: 2026-12-19
files: [src/ui/file_editor/sticky_lines.rs, vendor/gpui-base/src/input/base/state.rs, vendor/gpui-base/src/input/base/movement.rs, vendor/gpui-base/src/input/base/element.rs]
---

## 要做什么

IntelliJ 的 `ScrollingModelImpl.scrollToCaret` 先调 `stickyPanelAdjust`：把置顶行面板的高度从视图里扣掉、目标往上挪同样的高度，所以方向键把光标移到置顶行下面时会滚出来，导航的三分之一处也按剩下的视图算。Junction 的光标可以钻到置顶行下面看不见，导航后目标也偏上。

## 进度

### 2026-12-19

- 认领。
