---
id: fix-linux-shift-symbol-shortcuts
title: Linux 上 Shift + 符号 / 数字的快捷键（Ctrl+Shift+-、Ctrl+Shift+/、Ctrl+Shift+1…）按了没反应
features: 快捷键
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/fix-linux-shift-symbol-shortcuts
pr: 482
claimed: 2026-12-10
files: src/domain/keymap.rs（shifted_symbol_alias）, src/ui/keymap.rs（apply 里加绑别名）
---

## 要做什么

GPUI 在 Linux（X11 / Wayland，都走 xkb）上把 Shift + 符号键报成它打出来的字符、不带 Shift：Ctrl+Shift+- 到了是 `ctrl-_`，Ctrl+Shift+/ 是 `ctrl-?`，Ctrl+Shift+1 是 `ctrl-!`。Junction 绑快捷键时用的是 `DummyKeyboardMapper`（只有 Windows 有真的 keyboard mapper），`ctrl-shift--` 这种绑定在 Linux 上永远匹配不上。Xvfb 里实测：Ctrl+Shift+-（Collapse All）没反应，菜单里的 Collapse All 正常。默认 keymap 里受影响的有 Collapse / Expand All、Comment with Block Comment、Ctrl+Shift+数字的书签等二十多个。

做法：Linux / FreeBSD 上绑定时，带 Shift 的符号 / 数字键另外按 US 布局绑一个“实际到达的样子”（`ctrl-_`），显示照旧是 IntelliJ 的写法；keymap 改了快捷键时别名跟着解绑 / 重绑。

## 进度
