---
id: ux-alias-supertypes
title: "typealias、import 别名当父类型时找得到实现和父类"
features: ["typealias、import 别名当父类型"]
status: done
owner: "Claude Sonnet 5.6 / Megan"
branch: task/ux-alias-supertypes
pr: 800
claimed: 2026-12-26
files: [src/index/symbols.rs, src/index/store.rs, src/index/libraries.rs, src/index/hierarchy.rs, docs/FEATURES.md]
---

# typealias、import 别名当父类型

## 问题

`class A : Listener`（`typealias Listener = OnEvent`）和 `class B : Root()`（`import a.Base as Root`）
在 OnEvent / Base 上看不到实现标记，Go to Implementation、类型层级、Ctrl+U 都找不到。
IntelliJ 会解析别名。

## 进度

- 2026-12-26：`symbols.rs` 里 import 别名在提取时换回真名（`name_imported_aliases`），`typealias` 的
  `supers` 记它指向的类（`aliased_class`，缓存版本 23）；`ProjectIndex::subtypes_of` 顺着别名找子类，
  `hierarchy.rs` 的 `Scopes::through_alias` 往上找父类。别名和某个类同名时不展开（Signal 里
  `typealias RestoreResult = Result<…>` 和同名嵌套类会造成误报）。
