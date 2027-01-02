---
id: perf-shared-parse
title: 打字时同一份文本的解析和声明遍历只算一次
features: 编辑器性能
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/perf-shared-parse
pr:
claimed: 2027-01-02
files: src/index/symbols.rs, src/index/service.rs, src/index/store.rs, src/index/hierarchy.rs
---

## 要做什么

大 Kotlin 文件里每敲一个键，补全、sticky lines、gutter 标记、索引同步几个后台任务同时对同一份新文本解析和遍历声明（每次约 30 ms + 40 ms），gutter 标记等还绕过缓存再算一遍。改成同一份文本只算一次，其他人等结果。

## 进度
