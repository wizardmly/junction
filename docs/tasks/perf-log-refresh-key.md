---
id: perf-log-refresh-key
title: 性能：减少多仓库刷新 Log 时串行读取引用的等待
features: 第 2 节
status: done
owner: Codex / Jake
branch: task/perf-log-refresh-key
pr: 562
claimed: 2026-12-13
files: src/model.rs（仅 LogKey::load 和回归检查）
---

## 要做什么

每次刷新或改筛选条件时，LogKey 对所有仓库顺序执行 for-each-ref 和 rev-parse；实测这些命令是否值得跨仓库有限并行。必须保持原始仓库顺序、分支过滤、未提交仓库和游离 HEAD 的判断。单仓库保持原路径。

## 进度

- 2026-12-13：`LogKey::root_key` 保留同一根的两次 Git 查询和 HEAD 判断。单根或空列表直接计算，多根在 `LogKey::load` 按输入顺序分块，最多 4 组并行，按分块次序收集，返回的根顺序不变。各仓库 Git 控制台记录可能交错。
- Windows GNU，8 个实际本地工作树共用同一仓库，先试测 Git 命令串行、2、4、8 路各 5 次，中位数 481、312、190、161 ms，取 4 路兼顾延迟与进程数。再用项目 `bench_log_key` 交替各 7 次验证两版的键一致，8 根两次测量中位数分别 699 → 235 ms、826 → 276 ms。单根 106 → 103 ms。只计刷新前的键，不含读取日志和 UI。
- `root_order_and_head_filters_survive_parallel_refresh` 覆盖 5 根的次序、已在引用里的 HEAD、跟随 HEAD、未列入引用的游离提交、未提交分支、单根与空列表。Windows 合并工作树 1030 项通过、0 失败、26 忽略。设置 `JUNCTION_BENCH_ROOTS` 为逗号分隔的仓库路径，运行 `cargo test bench_log_key -- --ignored --nocapture` 可复测，期间引用不能变化。
