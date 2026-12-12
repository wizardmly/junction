---
id: ux-keymap-android-defaults
title: 核对 Android Studio 自有动作和工具窗口默认按键
features: [Keymap 页]
status: claimed
owner: Codex / Jake
branch: task/ux-keymap-android-defaults
pr:
claimed: 2026-12-13
files: [src/domain/keymap.rs, src/ui/keymap.rs]
---

## 要做什么

从 AS 源码和实际 keymap 核对 Logcat、Device Manager、Apply Changes 等动作的默认按键，并核对 Log、Commit 等工具窗口内部动作是否列入 Keymap。覆盖平台和切换方案。

## 进度

- 2026-12-13：从 [ux-keymap-mouse-abbrev-quicklists](ux-keymap-mouse-abbrev-quicklists.md) 拆出，PR #563 完成动作缩写。
