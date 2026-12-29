---
id: windows-close-on-escape
title: Local History 窗口和独立 Diff 窗口按 Esc 关闭
features: [M7]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/windows-close-on-escape
pr:
claimed: 2026-12-29
files: src/ui/local_history_window.rs, src/ui/diff_window.rs, docs/FEATURES.md
---

## 要做什么

IntelliJ 的 Local History 对话框（`HistoryDialog` 调 `closeOnEsc()`）和独立 Diff 窗口按 Esc 关闭。这里两个都是独立窗口，按 Esc 没反应。里面的控件用掉的 Esc（清选区、关查找栏）照旧。

## 进度
