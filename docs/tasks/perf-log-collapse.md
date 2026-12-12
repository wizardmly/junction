---
id: perf-log-collapse
title: 性能：降低 Git Log 折叠线性分支时的主线程开销
features: 第 2 节
status: done
owner: Codex / Jake
branch: task/perf-log-collapse
pr: 558
claimed: 2026-12-13
files: src/git/log.rs、src/git/refs.rs、src/model.rs（仅 apply_collapse 的引用判断）
---

## 要做什么

折叠和每次展开都同步构建子提交哈希表、重复判断内部节点并复制父列表。用按行索引的计数和隐藏标记替换冗余表，复用已知父行，只查询有无引用。以长链和分支交错样本对照可见提交、父边顺序、折叠数和耗时。

## 进度

- 2026-12-13：`collapse_linear` 先解析一次父行，按行记录子节点数量和可折叠的下一行。按父边顺序记录跳转，整张图标完隐藏行才生成可见提交，兼容父提交在前、外部父节点、同一合并的多条折叠边。复制可见行前释放临时索引。模型改用 `RepositoryRefs::has_refs`，只判断有无标签，不构造排序列表。
- Windows GNU，`rustc -O`，新旧实现交替各 7 次，模拟 10 万提交，中位数（毫秒）：纯线性 51.74 → 11.77，每 50 行合并、137 行一个引用 57.47 → 18.85，再局部展开 57.56 → 25.22，每行都有引用 94.69 → 50.20。两版均以同一集合查询引用，不含图形布局、渲染或 Git 进程。400 个合成有向无环图乱序对比全部可见提交、边及隐藏数量一致。
- 新增 `folds_each_parent_in_place_even_when_the_base_appears_first` 与 `bench_collapse_linear`。本地合并验证工作树 Windows GNU 1027 项通过、0 失败、25 忽略，单独运行基准通过。折叠仍在主线程计算。
