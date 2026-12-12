---
id: perf-log-selected-changes
title: 批量读取 Git Log 多选提交的文件变更
features: 第 2.4 节
status: done
owner: Codex / Jake
branch: task/perf-log-selected-changes
pr: 568
claimed: 2026-12-13
files: src/git/log.rs（多选文件变更查询和测试）、src/ui/log_view/details.rs（多选分支）
---

## 要做什么

同一仓库选中 2 至 100 条提交时，详情面板逐条启动 git diff。验证 git log --no-walk=unsorted 能按请求顺序一次返回每条提交与第一父提交之间的变更。对照本仓库非连续提交、根提交、空提交、合并提交和重命名。命令失败或响应不匹配时回退到逐条查询，不改变大选区、多仓库分组及每个文件的比较范围。

## 进度

- 2026-12-13：`batch_changes` 通过 `git log --no-walk=unsorted --root --diff-merges=first-parent` 返回每条提交的独立变更。以连续两个 NUL 分隔记录，校验顺序、数量和根提交标记。失败时 `rebuild_changes` 回到原有逐条查询。多仓库仍按仓库分组，单项和超过 100 项沿用既有逻辑，最早和最晚触及文件的版本范围不变。
- Windows、Git 2.55.0.windows.5，本仓库从 d11790ef 起最近 200 条中隔条选取、按从旧到新查询，5 轮交替中位数，2 条 77.51 → 39.25 ms，10 条 398.21 → 43.01 ms，100 条 4109.45 → 83.81 ms。每条变更的原始路径和状态均与旧命令一致，另对照含根提交和合并提交的 12 条混合记录。只计 Git 查询和输出分组，仍同步调用，未测 UI。
- 新增临时仓库用例，逐条比对根提交、空提交、带空格重命名、合并提交第一父版本和无效哈希。Windows GNU 合并回归 1036 通过、0 失败、26 忽略。
