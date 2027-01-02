---
id: perf-shared-parse
title: 打字时同一份文本的解析和声明遍历只算一次
features: 编辑器性能
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/perf-shared-parse
pr: 945
claimed: 2027-01-02
files: src/index/symbols.rs, src/index/service.rs, src/index/store.rs, src/index/hierarchy.rs
---

## 要做什么

大 Kotlin 文件里每敲一个键，补全、sticky lines、gutter 标记、索引同步几个后台任务同时对同一份新文本解析和遍历声明（每次约 30 ms + 40 ms），gutter 标记等还绕过缓存再算一遍。改成同一份文本只算一次，其他人等结果。

## 进度

- 2027-01-02：
  - `symbols::parse_once` 和新的 `shared_declared`（`extract_shared` / `declared_shared`）用 `OnceLock` 单飞：先到的算，其他人等；`once` 里用线程局部标记防止自己等自己。gutter 标记、`store::sync_text`、`hierarchy::declaration_at` 改走共享缓存。
  - perf 看到后台线程 19.6% 耗在 `Node::parent`：`unused_declarations` 为了拿根节点对每个节点爬到根；改成遍历时带着祖先列表（`File` 结构），顺带只有文本里有 `noinspection` 时才查前一个兄弟。声明遍历用 `Walker::in_object` 代替 `in_kotlin_object`。
  - 量法：scratchpad 的 typeperf.sh，BigProbe.kt 第 20000 行打 43 个键。只做单飞时几乎没变化（重复大多是先后发生），主要收益来自去掉 parent 查找。
  - 剩下：每键增量解析约 30 ms、声明整树遍历约 40 ms，做增量需要改 Walker。
