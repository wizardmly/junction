---
id: compose-extract-string
title: 在 @Composable 里抽取字符串资源用 stringResource
features: [M7]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/compose-extract-string
pr: 864
claimed: 2026-12-29
files: src/index/extract_string.rs, src/index/compose.rs, src/ui/file_editor/fixes.rs, docs/FEATURES.md
---

## 要做什么

在 `@Composable` 函数里对字符串字面量用 Extract string resource，现在写成 `context.getString(R.string.x)`（`context` 还要自己想办法）。Android Studio 写 `stringResource(R.string.x)` 并加 import。回调和 effect（`onClick`、`LaunchedEffect`、`remember`）里仍用 `getString`。

## 进度

2026-12-29：完成。

- `extract_string::literal_at` 多返回 `Receiver::Composable`；`composing` 复用 `compose::composable`，再排除回调（`on… = {`）和 `NOT_COMPOSING` 里的调用。
- 判断靠 lambda 前面的文本，不依赖库里函数的参数类型：没列到的非组合 lambda 仍会给 `stringResource`。
