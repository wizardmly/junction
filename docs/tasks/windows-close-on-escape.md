---
id: windows-close-on-escape
title: Local History 窗口和独立 Diff 窗口按 Esc 关闭
features: [M7]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/windows-close-on-escape
pr: 860
claimed: 2026-12-29
files: src/ui/local_history_window.rs, src/ui/diff_window.rs, docs/FEATURES.md
---

## 要做什么

IntelliJ 的 Local History 对话框（`HistoryDialog` 调 `closeOnEsc()`）和独立 Diff 窗口按 Esc 关闭。这里两个都是独立窗口，按 Esc 没反应。里面的控件用掉的 Esc（清选区、关查找栏）照旧。

## 进度

- 2026-12-29：`diff_window::close_on_escape(root, focus)` 给窗口根节点一个焦点（打开时就聚焦，Esc 马上可用），没被里面控件用掉的 Esc 冒泡到根节点时 `remove_window`。Local History 窗口复用它。独立编辑器窗口（Open Tab in New Window）IntelliJ 里 Esc 不关，没动。
- Linux Xvfb 实测：Local History 窗口按 Esc 关闭；Diff 独立窗口刚打开时、点进面板移动光标后按 Esc 都关闭。
