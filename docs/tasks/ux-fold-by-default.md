---
id: ux-fold-by-default
title: 体验：打开文件时默认折叠文件头注释和 import 列表（IntelliJ 的 Fold by default）
features: "编辑器 / 代码折叠"
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-fold-by-default
pr: 364
claimed: 2026-12-04
files:
  - src/domain/default_folds.rs
  - src/ui/file_editor.rs
  - src/settings.rs
  - src/ui/settings_dialog.rs
  - src/ui/file_editor/folds.rs
  - vendor/gpui-base/src/input/base/state.rs
---

## 要做什么

打开 nowinandroid 的文件，开头十几行的版权注释和一长串 import 都是展开的，要往下翻才看到代码。IntelliJ / AS 默认把文件头注释和 import 列表折起来（`CodeFoldingSettings` 的 `COLLAPSE_FILE_HEADER`、`COLLAPSE_IMPORTS` 默认 true），Settings › Editor › General › Code Folding 的 “Fold by default” 里可以关。

## 进度

- 2026-12-04：claim。
- 2026-12-04：完成。
  - `domain::default_folds::default_fold_lines(text, header, imports)`：文件开头（跳过空白）是 `/*` 时取那一行；第一个顶格的 `import ` 行。
  - vendor 编辑器加了 builder `fold_by_default(lines)`（标 `Junction:`），在第一次从语法树算出折叠范围（`update_fold_candidates`）后，把正好从这些行开始的范围折起，然后清空；没有范围从那行开始就什么也不做（所以 Java 的 import 不折）。
  - 设置：`DiffSettings::fold_file_header` / `fold_imports`（键 `diff_fold_file_header` / `diff_fold_imports`），Code Folding 页加了 “Fold by default” 一节。
  - `src/ui/file_editor/folds.rs` 的 `follow_folds`：光标变了且落在折起的区域里就调 vendor 的 `unfold_at`（以前没人调用，Go to Line 到 import 里光标会被藏住）。只在光标位置变了时才展开，所以光标在区域里时点 gutter 箭头折起不会马上又被打开。
  - 在 nowinandroid 上实测：MainActivity.kt / ForYouViewModel.kt 打开时版权头和 import 折起；Ctrl+G 到 25 行展开 import；光标在 import 里点 gutter 箭头能折起；再打字自动展开。
