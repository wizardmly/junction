---
id: ux-fold-by-default
title: 体验：打开文件时默认折叠文件头注释和 import 列表（IntelliJ 的 Fold by default）
features: "编辑器 / 代码折叠"
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-fold-by-default
pr:
claimed: 2026-12-04
files:
  - src/domain/default_folds.rs
  - src/ui/file_editor.rs
  - src/settings.rs
  - src/ui/settings_dialog.rs
  - vendor/gpui-base/src/input/base/state.rs
---

## 要做什么

打开 nowinandroid 的文件，开头十几行的版权注释和一长串 import 都是展开的，要往下翻才看到代码。IntelliJ / AS 默认把文件头注释和 import 列表折起来（`CodeFoldingSettings` 的 `COLLAPSE_FILE_HEADER`、`COLLAPSE_IMPORTS` 默认 true），Settings › Editor › General › Code Folding 的 “Fold by default” 里可以关。

## 进度

- 2026-12-04：claim。
