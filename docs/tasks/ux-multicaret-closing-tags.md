---
id: ux-multicaret-closing-tags
title: 多个光标时 XML / HTML 也自动补结束标签
features: docs/FEATURES.md 第 9 节（XML 里自动补结束标签）
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-multicaret-closing-tags
pr:
claimed: 2026-12-11
files: vendor/gpui-base/src/input/base/state.rs, docs/FEATURES.md
---

## 要做什么

XML / HTML 里输 `>` 补结束标签、`</` 补全、`/` 补 `/>` 只在一个光标时生效（vendor 的 `typed_edit` 要求单光标）。IntelliJ 的 TypedAction 在每个光标处各跑一遍 typed handler，多光标一起输 `<item>` 时每处都补 `</item>`。照着做：多个光标、都没有选区时，每个光标各自问一遍 typed hook，合成一次编辑、一步撤销。

## 进度
