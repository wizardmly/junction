---
id: perf-log-selection
title: 性能：Git Log 小选区直接定位提交，复制哈希不再复制整条提交
features: 第 2 节
status: done
owner: Codex / Jake
branch: task/perf-log-selection
pr: 560
claimed: 2026-12-13
files: src/ui/log_view/table.rs、src/git/log.rs（仅 CommitRows 的选区定位）、src/model.rs（仅选区查询）
---

## 要做什么

右键菜单、历史预览和复制版本号通过 selected_commits 扫描整个日志。复用 CommitRows 按哈希定位稀疏选区，保留全选时的顺序遍历，验证过期选择、重复选择、短哈希、前缀碰撞、跨仓库和复制顺序。

## 进度

- 2026-12-13：`CommitRows::selected` 用已有行号索引定位主选和附加选择，去重后按显示顺序返回，超过日志的 1/16 保持扫描。初测 1/8 处两种策略接近，故保守切换。模型通过 `selected_rows` 提供行号；菜单和详情按旧到新生成提交，复制版本号按新到旧只拼接哈希。
- Windows GNU，`rustc -O`，10 万条模拟提交，交替 7 次中位数（毫秒，含生成结果和回收，不含系统剪贴板）。选 2 条 3.275 → 0.002，选 1000 条 2.849 → 0.815，全选 50.16 → 36.27；复制所有哈希 52.70 → 12.92。切换点附近有波动，6252 条时取提交 4.48 → 4.78 ms，复制哈希 4.78 → 2.77 ms。
- 对照 11 种选区的提交列表和复制文本。新增 `selected_rows_stay_in_display_order_across_selection_sizes` 覆盖短哈希、16 位前缀碰撞、失效哈希、主选与附加重复、不同根和大小选区。Windows 本地合并验证工作树 1028 项通过、0 失败、25 忽略。未改全选时存储的哈希集合。
