---
id: ux-find-usages-speed
title: Find Usages 在大工程上变快；import as 别名和没起名的 companion object
features: 第 11 节
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-find-usages-speed
pr: 780
claimed: 2026-12-26
files: src/index/{nav,service,file_facts,symbols,anonymous,store}.rs, src/domain/modules.rs
---

## 要做什么

- 大工程上常见名字的 Find Usages 要几十秒。
- `import a.B as C` 之后用 `C` 的地方，Find Usages 不列，Go to Declaration 跳不过去。
- 没起名的 `companion object : X { … }` 不在 X 的 Go to Implementation 里。

## 进度

- 2026-12-26：做完。
  - 慢在三处：`ModuleGraph::module_of` 每个候选都 `format!`；每处用法都重新解析同一批文件；过滤和分类单线程。改成 `file_facts::keep_trees` 按线程记住语法树、`nav::retain_same` 和 `classify_usages` 按文件分给多核。
  - Signal（7167 个文件，4 核 Linux，release）上过滤耗时：`value` 25 s → 2.5 s，`id` 40 s → 5 s，`getId` 1.4 s → 0.17 s，`Recipient` 7.3 s → 1.1 s，结果条数一样。分类那一步原来单线程解析要 1.7–2.9 s。索引本身不慢（全量 3 s，无改动重扫 0.2 s）。
  - 别名：`nav::aliased_import`（Go to Declaration）、`usages_with` 里补别名的命中。
  - 伴生对象：按匿名类收（`anonymous.rs`，名字 “Companion in Foo”），缓存版本升到 21。
  - 没做：Find Usages 结果不分批显示（要全部过滤完才出来）；`typealias` 写的父类型。
