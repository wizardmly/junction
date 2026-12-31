---
id: popups-close-on-focus-loss
title: Search Everywhere / Find in Files 在焦点移走后自动关闭
features: [M3]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/popups-close-on-focus-loss
pr:
claimed: 2026-12-31
files: src/ui/search_everywhere.rs, src/ui/find_popup.rs, src/ui/workspace/search.rs
---

## 要做什么

Search Everywhere 打开时按 Alt+7 等工具窗快捷键，焦点移走但弹窗留在原处，Esc 和输入都到不了它。IntelliJ 里 SearchEverywhereUI 的 onFocusLost 会关闭弹窗；Find in Files 没有钉住时同样应关闭。

## 进度
