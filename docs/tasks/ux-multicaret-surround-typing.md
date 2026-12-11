---
id: ux-multicaret-surround-typing
title: 多光标 / 列选择时输入引号或括号把每个选区各自包起来
features: docs/FEATURES.md 第 49 节
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-multicaret-surround-typing
pr: 513
claimed: 2026-12-11
files: vendor/gpui-base/src/input/base/state.rs, docs/FEATURES.md
---

## 要做什么

“选中文字后输入引号或括号把它包起来”（Smart Keys 的 Surround selection on typing quote or brace）现在只在单个选区时生效，多光标或列选择模式下输入 `"`、`(` 等会把每个选区都替换掉。IntelliJ 的 `SelectionQuotingTypedHandler` 是按光标逐个执行的：每个有选区的光标各自包起来，没有选区的光标照常输入。

## 进度

- 2026-12-11：
  - vendor `InputState::surround_edits_at_carets(text)`：多光标输入时先走这条，对每个选区调 `surround_selection_text`，包得起来的换成包好的文字、选区留在中间的原文字上（方向不变），其余光标照常插入；一个都包不起来时返回 None，走原来的路径。编辑一次提交、一步撤销，活动光标不变。条件和单选区共用 `surrounds_on_typing()`（设置开、代码编辑器、非静默替换、不在输入法组字中）。
  - 列选择模式下包好后去掉 `column_anchor`（块的列已经变了），之后 Shift+方向键从新选区重新开始。
  - 测试：vendor `test_typed_quote_surrounds_every_selection`；Xvfb 里列选择三行的 `foo` / `bar` / `baz` 后输 `"` 再输 `(`，得到 `"(foo)"` 等，Ctrl+Z 一次撤回一层。
