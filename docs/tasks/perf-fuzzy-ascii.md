---
id: perf-fuzzy-ascii
title: 性能：减少模糊搜索逐个检查 ASCII 名称的开销
features: 第 12 节
status: done
owner: Codex / Jake
branch: task/perf-fuzzy-ascii
pr: 553
claimed: 2026-12-13
files: src/index/nav.rs（仅 Fuzzy、score_prepared 和对应测试）
---

## 要做什么

文件搜索在 10 万条路径里无命中仍需约 18 毫秒，耗时来自名称和路径逐个匹配。验证 ASCII 快速排除与短查询打分，保留 Unicode、驼峰、连续分数和长度扣分。用旧实现对照命中和得分；同一作者的 perf-file-search 只改排序与候选保留，两者分别验证。

## 进度

- 2026-12-13：`Fuzzy::score` 对 128 字节内的 ASCII 候选用 `score_ascii` 按字节排除不匹配，单字符直接判断前缀、词首和子串。长名称和非 ASCII 沿用字符路径。驼峰得分已经不低于子串时，`combine` 跳过子串扫描。
- Windows GNU，`rustc -O`，两版都使用 #551 的候选保留逻辑，只变更打分。仓库 3183 条路径（`git ls-files -z`）交替各 41 次，中位数（毫秒）：`a` 0.707 → 0.293，`rs` 1.041 → 0.693，`src/ui` 0.403 → 0.302，`xyz` 0.388 → 0.240，`FileEditor` 0.398 → 0.272。全通配 `*` 不走打分，0.134 → 0.136。沿用 #551 的 10 万路径样本交替各 9 次：`a` 19.02 → 5.33，`ma` 34.00 → 15.41，`xyz` 20.13 → 9.72。
- 10 万组 ASCII 打分、300 组混合字符与路径结果和原实现一致。新增 `ascii_scores_agree_with_character_scoring` 对照通用路径，覆盖长度边界、大小写、Unicode 和分隔符。与 #551、#552 一起在 Windows GNU 跑全量测试，1019 项通过，2 项 JDK 失败与基线一致。
