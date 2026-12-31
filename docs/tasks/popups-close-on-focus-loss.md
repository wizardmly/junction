---
id: popups-close-on-focus-loss
title: Search Everywhere / Find in Files 在焦点移走后自动关闭
features: [M3]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/popups-close-on-focus-loss
pr: 894
claimed: 2026-12-31
files: src/ui/search_everywhere.rs, src/ui/find_popup.rs, src/ui/workspace/search.rs
---

## 要做什么

Search Everywhere 打开时按 Alt+7 等工具窗快捷键，焦点移走但弹窗留在原处，Esc 和输入都到不了它。IntelliJ 里 SearchEverywhereUI 的 onFocusLost 会关闭弹窗；Find in Files 没有钉住时同样应关闭。

## 进度

- 2026-12-31：`SeEvent::FocusLost` / `FindEvent::FocusLost`，两个弹窗在 `new` 里对自己的 `focus` 注册 `cx.on_focus_out`；`workspace/search.rs` 收到后只隐藏弹窗，焦点留在它去的地方（不走 `close_popups`，它会把焦点抢回打开前的位置）。弹窗里的下拉菜单是子元素，焦点仍在弹窗内，不会误关。Find in Files 钉住、窗口不在前台、有对话框（Replace All 确认）时不关。Linux Xvfb 实测；Windows 需真机验证。
