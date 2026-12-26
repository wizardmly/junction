---
id: ux-view-binding
title: view binding 的 Go to Declaration 和 Find Usages
features: 第 11 节
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-view-binding
pr: 784
claimed: 2026-12-26
files: src/index/view_binding.rs, src/index/{nav,service,related}.rs
---

## 要做什么

view binding 的类在 `build/` 里生成、不进索引，`ActivityMainBinding`、`binding.titleText` 上 Ctrl+B 没反应，Find Usages 一个 `@+id` 也看不到经 binding 的用法。

## 进度

- 2026-12-26：做完。逻辑在 `index/view_binding.rs`（`at` 给跳转，`usages` 给查找）。没做：data binding 表达式、Rename id 时改字段名、字段补全。
