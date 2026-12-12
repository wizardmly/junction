---
id: perf-replace-all-paths
title: 性能：Replace All 只定位需要替换的文件
features: 第 12 节
status: done
owner: Codex / Jake
branch: task/perf-replace-all-paths
pr: 557
claimed: 2026-12-13
files: src/index/text_search.rs（搜索调度）、src/ui/find_popup.rs（replace_everywhere）
---

## 要做什么

Replace All 先构建不限行数的搜索结果，仅为了按文件去重。验证只判断每个文件有无合格命中，复用并行扫描与掩码过滤，保持文件顺序、注释过滤、空匹配处理与写入前重新读取。对比稀疏和密集命中，避免搜索性能回退。

## 进度

- 2026-12-13：`scan_files` 复用并行读取、掩码和文件顺序，最多 16 个线程且不超过文件数。`matching_files` 只保留有合格匹配的文件，普通搜索在首个非空匹配处即可判定。上下文过滤仍走 `occurrences`。原来会构造所有命中行的预览和高亮，再复制全部路径去重。写入前仍重新读取命中文件，沿用原来的替换、顺序和错误处理。
- Windows GNU release，交替各 9 次，比较旧版无限制全文预览加路径去重与新版文件筛选，中位数（毫秒）：10 万行 30 万处命中 44.197 → 0.848，10 万行末尾仅一处 1.730 → 0.682，128 个小文件 4.371 → 3.178。仅测写入前的文件筛选。相同样本的普通搜索预览分别为 36.098 → 35.827、1.723 → 1.343、1.616 → 1.601。
- 新增 `replacement_paths_match_full_search_without_previews`，对照完整搜索的文件列表。掩码、空正则匹配、注释和字符串、重复路径、缺失及非文本文件、路径顺序通过，模块共 8 项通过。
- 2026-12-13：同步 master 的 #552 后，所有上下文都用惰性迭代器取首个非空有效匹配。合并保留按上限生成预览和对完整文件计数的逻辑。模块回归 10 项通过、1 项基准忽略。
