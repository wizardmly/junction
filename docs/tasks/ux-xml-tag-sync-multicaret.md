---
id: ux-xml-tag-sync-multicaret
title: 多个光标时同步改开始 / 结束标签名
features: [M9]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-xml-tag-sync-multicaret
pr: 625
claimed: 2026-12-17
files: [vendor/gpui-base/src/input/base/state.rs, docs/FEATURES.md]
---

## 要做什么

Simultaneous '<tag></tag>' editing（IntelliJ 的 `XmlTagNameSynchronizer`）现在只在一个光标时生效。IntelliJ 在文档改动前给每个光标各建一对标记（`caretModel.getAllCarets()`），所以多个光标同时改几个标签名时，每个标签的另一半都跟着改。照这个补上：

- 多个光标各自在标签名里输入、退格、Delete 时，各自的结束（或开始）标签名跟着改，一次撤销全部回去；
- 有的光标不在标签名里时，只同步在的那些；
- 名字删空后再输入仍然同步（每个光标各记一对范围）。

## 进度

- 2026-12-17：做完。vendor `InputBaseState::linked_name_edits`（原来的 `linked_name_edit` 只认一个光标）：每个编辑按它的光标找一对名字（先看上次留下的 `linked_ranges`，现在是 `Vec`，每个光标一对，所以删空的名字还认得），另一半只改变化的那一段（不再整个名字替换，这样 `is_adjacent_batch` 能把连续输入合成一步撤销）；一个标签两半都有光标、或两对的另一半重叠时这两个都不同步。返回的 `LinkedEdits` 带上所有编辑、每个光标（按 id）的新位置和新的成对范围。`replace_text_in_ranges` 里按 pending intent（没有时纯插入算 Typing）开事务。
- 坑：撤销重放走 `replace_text_in_range_silent`，`replaying_history` 只在有 inline token 时才为真，所以以前重放的删除也会被同步（单光标时碰巧对，多光标时改乱）；现在 `undo_manager.is_ignoring()` 时不同步。
- 坑：vendor 的单测要 `cd vendor/gpui-base && cargo test --manifest-path Cargo.toml --lib`（CI 不跑）；master 上本来就有 8 个失败（alt 拖动列选、soft wrap 的 Shift+End、toast 堆叠），和这里无关。
- Xvfb：选中 `<Item` 后 Alt+J 得到两个光标，输 `s` 两个标签的两半都变 `Items`；删空后输 `Row` 两处都是 `<Row></Row>`，一次 Ctrl+Z 回到空名字。
