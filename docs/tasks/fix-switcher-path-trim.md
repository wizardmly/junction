---
id: fix-switcher-path-trim
title: Recent Files / Switcher 底部路径按宽度截断，放得下就不加 “…”
features: [Recent Files]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/fix-switcher-path-trim
pr:
claimed: 2026-12-08
files: [src/ui/switcher.rs]
---

## 要做什么

IntelliJ 的 Switcher（Recent Files、Ctrl+Tab）底部路径用 `SwingTextTrimmer.THREE_DOTS_AT_LEFT`（Switcher.kt），只在放不下时才从左边截断。这里固定截成 110 个字符，弹窗里明明还有空位，路径也被截成 “…claude/repos/…”。

## 进度
