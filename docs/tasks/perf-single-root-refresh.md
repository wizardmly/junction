---
id: perf-single-root-refresh
title: 并行读取单仓库刷新所需的独立 Git 信息
features: 第 3 节
status: done
owner: Codex / Jake
branch: task/perf-single-root-refresh
pr: 569
claimed: 2026-12-13
files: src/model.rs（仅单仓库快照、根分支和对应测试）
---

## 要做什么

单仓库刷新依次读取 refs、status、web 信息，最后会重复执行 symbolic-ref。对没有从多仓库状态中得到快照的情况，并发执行相互独立的读取，同路径复用当前分支，保留其他路径单独查询和原错误处理。比较实际仓库读取，验证未提交、分离 HEAD、不同仓库和暂存状态。

## 进度

- 2026-12-13：`load_active_repo` 让 refs、工作区状态、托管站点查询并行，保留 refs 和 status 的错误传播顺序；`root_info` 仅在路径等于当前仓库根时复用 `refs.current_branch`。多仓库仍使用原有按根调度，未在每个根内额外开线程。
- Windows GNU、Git 2.55.0.windows.5，在本任务工作树交替执行原流程和新 Rust 函数各 7 次，逐轮核对全部引用、当前分支、HEAD、最近分支、收藏、远端列表、状态、托管站点和根分支，读取中位数 500.02 → 298.94 ms。不包含日志查询和界面绘制。
- 新增两个临时仓库的回归用例，覆盖暂存变更、托管信息、切换根、分离 HEAD、未出生分支。本地 Windows GNU 合并回归 1038 通过、0 失败、26 忽略。
