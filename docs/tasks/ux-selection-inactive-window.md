---
id: ux-selection-inactive-window
title: 窗口不激活时编辑器里的选区照样显示（同 IntelliJ）
features: 编辑器（多光标与选区）
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-selection-inactive-window
pr: 492
claimed: 2026-12-10
files: vendor/gpui-base/src/input/base/element.rs（几行）
---

## 要做什么

切到别的应用（或者窗口失去激活）时，编辑器里的选区、Find 的匹配高亮整个消失，回来才重新出现。原因是 vendor 输入框的 `paint` 只在 `window.is_window_active()` 时画选区。IntelliJ 的编辑器在窗口不激活时选区照样显示（只是光标不闪），比如开着选区去别的应用里对照代码。

## 进度

- 2026-12-10：
  - `InputElement::paint`：多行输入框（编辑器）在窗口不激活时也画选区和搜索匹配；鼠标悬停高亮照旧只在激活时画；单行输入框不变（和 Swing 文本框一样失去激活就不显示选区）。光标本来就只在激活且有焦点时显示，没动。
  - Linux Xvfb 实测：Xvfb 没有窗口管理器，窗口一直不激活，之前 Select All 看不到底色（上一个任务 ux-column-mode-shift-click 里发现的），现在能看到。
