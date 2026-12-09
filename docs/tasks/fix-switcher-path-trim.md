---
id: fix-switcher-path-trim
title: Recent Files / Switcher 底部路径按宽度截断，放得下就不加 “…”
features: [Recent Files]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/fix-switcher-path-trim
pr: 419
claimed: 2026-12-08
files: [src/ui/switcher.rs]
---

## 要做什么

IntelliJ 的 Switcher（Recent Files、Ctrl+Tab）底部路径用 `SwingTextTrimmer.THREE_DOTS_AT_LEFT`（Switcher.kt），只在放不下时才从左边截断。这里固定截成 110 个字符，弹窗里明明还有空位，路径也被截成 “…claude/repos/…”。

## 进度

- 2026-12-08：`switcher.rs` 底部路径改用 gpui 的 `text_ellipsis_start()`（外层 `min_w_0` + `overflow_hidden` + `whitespace_nowrap`），按实际宽度从左截断；删掉按字符数截断的 `trim_start` 和它的测试。Linux 实测：`/home/claude/repos/nowinandroid/core/data/src/main/kotlin/…/repository` 完整显示；再深两层目录时显示成 “…oogle/samples/…/another_long_nested_folder”。
