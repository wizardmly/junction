---
id: perf-rollback-head-check
title: 批量查找回滚文件在 HEAD 中的记录
features: 第 3 节
status: done
owner: Codex / Jake
branch: task/perf-rollback-head-check
pr: 567
claimed: 2026-12-13
files: src/git/patch.rs（rollback_with 及测试）
---

## 要做什么

回滚前逐项执行 cat-file -e，每百个文件就要启动百次 Git。对多选以 ls-tree 仅确认 HEAD 中完整路径匹配的 blob，未确认的文件和命令异常仍逐项查询。保留删除开关、重命名、首次提交前和单选行为。用临时仓库对照 Git 子进程查询时间和完整回滚结果。

## 进度

- 2026-12-13：`head_blobs` 在多选时按每批最多 128 条路径执行 `git --literal-pathspecs ls-tree -z --full-tree`，只采信完整路径命中的 blob。缺失、gitlink、命令失败等未确认项仍走 `cat-file -e`。单选保留原查询，首次提交前不查树。回滚的 rm、restore 命令与删除开关未改。
- Windows GNU、Git 2.55.0.windows.5，独立仓库对照顺序检查、分批 cat-file 和 ls-tree，100 个已跟踪文件只查 HEAD 分别为 4034、191、48 ms。再在本地集成树临时并列执行新旧 `rollback_with`，100 个已修改文件分布于 10 个含空格目录，5 轮交替中位数 5152 → 280 ms，每次核对所有文件内容和空状态。未测 UI，新增文件仍需单项操作。
- 新增真实临时仓库回归，覆盖中文和空格路径、已删除文件、保留和删除新增副本、未选择的暂存改动及无效版本。Windows GNU 合并回归 1035 通过、0 失败、26 忽略。
