---
id: lookup-position
title: 补全弹窗的位置照 IntelliJ：文字对齐前缀，下方放不下时放到行上方
features: [M7]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/lookup-position
pr:
claimed: 2026-12-18
files: [vendor/gpui-component/src/input/popovers/completion_menu.rs]
---

## 要做什么

照 IntelliJ 的 `LookupUi.calculatePosition`：

- 弹窗从前缀开头往左移一个“文字缩进”（图标和内边距），让候选项的文字正好在已经输入的前缀下面。
  现在弹窗左边在光标处，文字比前缀靠右一截；
- 编辑器下方放不下、上方空间更大时，弹窗放到当前行上面。现在是整体往上挪到窗口里，会盖住正在输入的那一行。

## 进度
