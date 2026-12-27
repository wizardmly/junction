---
id: perf-module-graph
title: 性能：模块多的项目里建 Gradle 模块依赖图太慢
features: 性能
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/perf-module-graph
pr: 829
claimed: 2026-12-27
files: src/domain/modules.rs, src/domain/project_structure.rs
---

## 要做什么

`ModuleGraph::build` 为每个依赖把所有模块的目录名重新规整一遍再比较。448 个模块的工程里打开项目读索引缓存要 344 ms，其中 320 ms 花在这里；保存一个 build.gradle 也要卡同样久。

## 进度

- 2026-12-27：做完。两处耗时：每个依赖线性扫描所有模块并重新规整目录名（约 140 ms），改成建一次哈希表；`project_structure::property` 每次调用都编译正则（约 180 ms），改成按属性名缓存。顺带让依赖路径先按所在 Gradle 构建解析。
  量法：nowinandroid + compose-samples 复制 8 份（448 个 build.gradle.kts、5.9k 源文件），`JUNCTION_BENCH=… cargo test --release bench_backend`。读缓存 344→43 ms，`refresh_file`（build.gradle）323→26 ms。
