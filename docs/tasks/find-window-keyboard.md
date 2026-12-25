---
id: find-window-keyboard
title: Find 窗口用键盘操作，单击只选中
features: "Find Usages（Alt+F7）"
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/find-window-keyboard
pr:
claimed: 2026-12-25
files: src/ui/find_view.rs、src/domain/tree_keys.rs（新）、src/ui/workspace/files.rs、src/ui/workspace/search.rs、src/ui/workspace/mod.rs
---

## 要做什么

Find Usages 出结果后，IntelliJ 激活 Find 窗口（`UsageViewManagerImpl.showToolWindow(true)`），选中第一行：
方向键移动，左右键展开收起，Enter / F4 打开，单击只选中（预览在右边，`isAutoScrollToSource` 默认关）。
我们的焦点留在编辑器，Find 窗口不能用键盘选，单击就跳走。

## 进度

### 2026-12-25

- 认领。
