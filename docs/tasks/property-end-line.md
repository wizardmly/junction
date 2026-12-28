---
id: property-end-line
title: Kotlin 属性的范围包含它的 getter / setter
features: 索引 / 结构视图
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/property-end-line
pr: 841
claimed: 2026-12-28
files: src/index/symbols.rs、src/index/store.rs、src/index/libraries.rs
---

## 要做什么

tree-sitter-kotlin 把换行写的 `get()` / `set(v)` 放在属性声明旁边，索引里属性的结束行停在 `val` 那一行。光标在 getter 里时，结构视图的 Always Select Opened Element 等按声明范围找所在元素的功能认不出这个属性。IntelliJ 里访问器是属性的一部分。

## 进度

- 2026-12-28：完成。`index/symbols.rs` 里 Kotlin `property_declaration` 的 `end_line` 取紧跟的 `getter` / `setter` 的末行；`store::CACHE_VERSION` 24、`libraries::CACHE_VERSION` 23。语料核对（nowinandroid + compose-samples 4174 个顶层和类内声明）：没有漏掉的声明，归属都对。

