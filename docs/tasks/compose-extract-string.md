---
id: compose-extract-string
title: 在 @Composable 里抽取字符串资源用 stringResource
features: [M7]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/compose-extract-string
pr:
claimed: 2026-12-29
files: src/index/extract_string.rs, src/index/compose.rs, src/ui/file_editor/fixes.rs, docs/FEATURES.md
---

## 要做什么

在 `@Composable` 函数里对字符串字面量用 Extract string resource，现在写成 `context.getString(R.string.x)`（`context` 还要自己想办法）。Android Studio 写 `stringResource(R.string.x)` 并加 import。回调和 effect（`onClick`、`LaunchedEffect`、`remember`）里仍用 `getString`。

## 进度
