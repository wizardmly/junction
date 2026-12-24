---
id: perf-completion-big-file
title: 性能：大文件里打字时的补全、收集声明
features: 性能
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/perf-completion-big-file
pr:
claimed: 2026-12-24
files: src/index/symbols.rs, src/index/presentation.rs, src/infra/index_code_model.rs
---

## 要做什么

9800 行的 Kotlin 文件里每敲一个键，后台约 60 ms CPU，其中补全 49 ms：

- 本文件的声明从头收集两遍（`file_symbols` 没用 `extract_shared`）；
- `completion_texts` 给整个文件的每个声明算参数和类型，用到的只有光标外面的类和顶层的；
- `symbols::Walker` 每个语法节点都按名字比一遍规则、新建一个游标，建索引时也一样。

## 进度

### 2026-12-24

- 认领。
