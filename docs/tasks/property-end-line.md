---
id: property-end-line
title: Kotlin 属性的范围包含它的 getter / setter
features: 索引 / 结构视图
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/property-end-line
pr:
claimed: 2026-12-28
files: src/index/symbols.rs、src/index/store.rs、src/index/libraries.rs
---

## 要做什么

tree-sitter-kotlin 把换行写的 `get()` / `set(v)` 放在属性声明旁边，索引里属性的结束行停在 `val` 那一行。光标在 getter 里时，结构视图的 Always Select Opened Element 等按声明范围找所在元素的功能认不出这个属性。IntelliJ 里访问器是属性的一部分。

## 进度
