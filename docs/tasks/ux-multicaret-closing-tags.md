---
id: ux-multicaret-closing-tags
title: 多个光标时 XML / HTML 也自动补结束标签
features: docs/FEATURES.md 第 9 节（XML 里自动补结束标签）
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-multicaret-closing-tags
pr: 509
claimed: 2026-12-11
files: vendor/gpui-base/src/input/base/state.rs, docs/FEATURES.md
---

## 要做什么

XML / HTML 里输 `>` 补结束标签、`</` 补全、`/` 补 `/>` 只在一个光标时生效（vendor 的 `typed_edit` 要求单光标）。IntelliJ 的 TypedAction 在每个光标处各跑一遍 typed handler，多光标一起输 `<item>` 时每处都补 `</item>`。照着做：多个光标、都没有选区时，每个光标各自问一遍 typed hook，合成一次编辑、一步撤销。

## 进度

- 2026-12-11：vendor `typed_edits_at_carets`：多个光标、都没有选区、单个字符时，每个光标用输入前的文本问一遍 typed hook（没有编辑的光标照常插入这个字符），按位置排好、算出编辑后每个光标的位置；编辑重叠或 hook 什么都不改时返回 None 走原来的路。`replace_text_in_range` 的多光标分支先试它：一个事务、记录前后光标（光标保留原 id，活动光标不变）、照常调 `on_text_typed`。vendor 测试 `test_typed_hook_at_every_caret`。Xvfb：XML 里列选择模式三行光标输 `<item>` 三行都补 `</item>`，再输 `x` 都在标签中间。顺带发现：XML 空行按 End 会把 4 格缩进换成 0 格（`proper_indent` 只看括号，不看没关的标签），另开任务修。
