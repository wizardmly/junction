---
id: ux-structure-kotlin-icons
title: 体验：Structure 窗口、Go to Symbol 里的类型和 Kotlin 成员用 Android Studio 的图标
features: "Structure 窗口；Go to Symbol"
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-structure-kotlin-icons
pr: 445
claimed: 2026-12-09
files:
  - src/index/nav.rs
  - src/ui/navigate.rs
  - src/ui/project_view.rs
  - src/ui/structure_view.rs
  - src/ui/search_everywhere.rs
  - src/ui/workspace/navigation.rs
---

## 要做什么

Android Studio 的 Structure 窗口和 Go to Symbol / File Structure 弹窗里，图标来自元素自己的 `getIcon`（Kotlin 是 `KotlinIconProvider` 的 PSI 版）：Kotlin 类带 Kotlin 角标，`object`、抽象类、注解各有图标；属性按 `val` / `var` 分 FIELD_VAL / FIELD_VAR；函数分扩展、抽象、`suspend`。Junction 这几处只按符号种类画，类都是普通类图标、Kotlin 属性是 Java 的 Property 图标。索引里已经记了这些（`Symbol.detail`），只差画出来。

## 进度

- 2026-12-09：做完。
  - `index::nav::SymbolMatch` 加 `detail`（符号的 `Symbol.detail`），`search_symbols` / `file_symbols` 都填上。
  - `ui/navigate.rs` 新的 `match_icon(&SymbolMatch)`：类型走 `project_view::class_kind_of` + `class_icon`（和 Project 窗口同一套，`.kt` / `.kts` 带 Kotlin 角标）；Kotlin 成员走 `kotlin_member_icon`，照 IntelliJ `KotlinIconProvider` 的 PSI 版顺序（扩展 > 成员的抽象 > suspend），其余还是 `symbol_icon(kind)`。
  - `project_view::class_kind` 拆出 `class_kind_of(kind, detail)`。
  - 用在 Structure 窗口、File Structure（`workspace/navigation.rs`）、Search Everywhere 的 Symbols / Classes。
  - 没做：可见性小图标；`object` 里的函数 IntelliJ 画成 Function（它的父级不是 KtClass），Junction 还画成方法。
