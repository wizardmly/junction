---
id: ux-sticky-lines
title: 编辑器 Sticky Lines（滚动时顶部固定外层声明行）
features: 编辑器 › 显示
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-sticky-lines
pr:
claimed: 2026-12-11
files: src/index/sticky_lines.rs, src/ui/file_editor/sticky_lines.rs, src/ui/file_editor.rs, src/settings.rs, src/ui/settings_dialog.rs, vendor/gpui-base/src/input/base/state.rs, docs/FEATURES.md
---

## 要做什么

Android Studio（IntelliJ 2024.1 起）默认开着 Sticky Lines：往下滚时，光标外层的类、方法、lambda 等的首行固定在编辑器顶部（最多 5 行），作用域结束时被下一行顶出去；点固定行跳过去。照 IntelliJ 的 `StickyLinesCollector` / `VisualStickyLines` / `StickyLinesPanel` 做。

## 进度
