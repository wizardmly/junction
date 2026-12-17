---
id: ux-xml-tag-sync-multicaret
title: 多个光标时同步改开始 / 结束标签名
features: [M9]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-xml-tag-sync-multicaret
pr:
claimed: 2026-12-17
files: [vendor/gpui-base/src/input/base/state.rs, docs/FEATURES.md]
---

## 要做什么

Simultaneous '<tag></tag>' editing（IntelliJ 的 `XmlTagNameSynchronizer`）现在只在一个光标时生效。IntelliJ 在文档改动前给每个光标各建一对标记（`caretModel.getAllCarets()`），所以多个光标同时改几个标签名时，每个标签的另一半都跟着改。照这个补上：

- 多个光标各自在标签名里输入、退格、Delete 时，各自的结束（或开始）标签名跟着改，一次撤销全部回去；
- 有的光标不在标签名里时，只同步在的那些；
- 名字删空后再输入仍然同步（每个光标各记一对范围）。

## 进度
