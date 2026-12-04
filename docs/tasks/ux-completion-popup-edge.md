---
id: ux-completion-popup-edge
title: 体验：光标靠右时补全弹窗和 Alt+Enter 菜单不再被窗口截掉
features: "体验"
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-completion-popup-edge
pr: 359
claimed: 2026-12-04
files:
  - vendor/gpui-component/src/input/popovers/completion_menu.rs
  - vendor/gpui-component/src/input/popovers/code_action_menu.rs
---

## 要做什么

在长行末尾（光标靠近窗口右边）打字时，补全弹窗从光标处往右展开，超出窗口的部分被截掉，看不到候选项的包名，甚至只剩一小条。语言服务器的代码操作菜单也一样。IntelliJ 的补全列表在放不下时整体往左挪。

## 进度

- 2026-12-04：两个弹窗改用 `anchored().position(光标下方的窗口坐标).snap_to_window_with_margin(8px)`（gpui 按量出的大小把它挪回窗口内），不再用相对编辑器的 `absolute().left/top`；最大宽度按窗口宽度减边距算（原来用的是相对编辑器的 x，算出来的宽度不对）。Signal-Android 的 MessageTable.kt 第 1673 行末尾实测：补全列表整块挪到窗口内，包名完整显示；Alt+Enter 菜单也在窗口内。Linux 实测。
