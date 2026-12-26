---
id: ux-alias-supertypes
title: "typealias、import 别名当父类型时找得到实现和父类"
features: ["实现 / 父类导航"]
status: claimed
owner: "Claude Sonnet 5.6 / Megan"
branch: task/ux-alias-supertypes
pr:
claimed: 2026-12-26
files: [src/index/symbols.rs, src/index/store.rs, src/index/hierarchy.rs, docs/FEATURES.md]
---

# typealias、import 别名当父类型

## 问题

`class A : Listener`（`typealias Listener = OnEvent`）和 `class B : Root()`（`import a.Base as Root`）
在 OnEvent / Base 上看不到实现标记，Go to Implementation、类型层级、Ctrl+U 都找不到。
IntelliJ 会解析别名。

## 进度
