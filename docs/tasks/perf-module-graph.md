---
id: perf-module-graph
title: 性能：模块多的项目里建 Gradle 模块依赖图太慢
features: 性能
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/perf-module-graph
pr:
claimed: 2026-12-27
files: src/domain/modules.rs
---

## 要做什么

`ModuleGraph::build` 为每个依赖把所有模块的目录名重新规整一遍再比较。448 个模块的工程里打开项目读索引缓存要 344 ms，其中 320 ms 花在这里；保存一个 build.gradle 也要卡同样久。

## 进度
