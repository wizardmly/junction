---
id: perf-change-file-tree
title: 减少变更文件树构建时的路径复制
features: 第 2.4 节
status: done
owner: Codex / Jake
branch: task/perf-change-file-tree
pr: 572
claimed: 2026-12-13
files: src/ui/common.rs（DirNode、grouped_file_tree、file_tree_with、build_items 及测试）
---

## 要做什么

Commit、Git Log 和历史文件树按目录分组时，为每个路径创建临时分段数组，每次查找都复制目录名。改为在构建树期间借用路径切片并复用分组逻辑，保持已有分组、目录压缩、稳定 ID、文件顺序和展开状态。对照 500 组随机路径和 3 万条深层路径并验证实际 TreeItem 构建。

## 进度

- 2026-12-13：`DirNode::insert` 借用输入路径和目录片段，`grouped_file_tree` 与 `file_tree_with` 共用拆分逻辑。省去逐路径临时数组、相对路径复制和目录重复分配。`build_items` 按当前层目录和文件总数预留节点，最终节点仍持有完整 ID 和标签。
- Windows GNU，在集成树临时并排编译新旧实现，使用真实 GPUI `TreeItem`，未优化测试构建，交替 9 轮中位数，3 万条 Kotlin 路径（50 个模块、500 个末级目录）分目录建树 72.58 → 46.39 ms，`file_tree` 66.87 → 43.00 ms。同级文件 29.26 → 24.79 ms。逐节点比对 ID、标签、子节点顺序和展开状态，不含绘制。
- 独立优化构建以简化节点对照 500 组随机路径，含空片段、混合分隔符、Unicode、模块和多仓库组，结果一致。新增嵌套根和模块回归。Windows GNU 合并回归 1044 通过、0 失败、26 忽略。
