---
id: completion-first-parse
title: 补全漏掉的候选和第一次的耗时
features: 编辑器 / 补全
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/completion-first-parse
pr: 740
claimed: 2026-12-23
files: src/infra/index_code_model.rs, src/usecase/complete_code.rs, src/index/presentation.rs, src/domain/class_stub.rs
---

## 要做什么

- 补全要读候选的声明（参数、类型、能否访问），第一次用到的文件逐个读入解析：nowinandroid 里打两个字母平时 14 ms，第一次遇到一批库文件时 300 ms 以上。改成并行。

## 进度

### 2026-12-23

- 认领。
- `index_code_model::read_ahead`：`describe` 前把没读过的文件分给几个线程解析。`TextsCache`：以前满 256 个就全清，`_Arrays.kt`（140 ms）一轮里被解析了 10 次；现在留 512 个，满了清掉最久没用的一半。
- 比较前后结果时发现候选被挤掉：`re` 只有 4 项。`complete_code::complete` 改成边 `describe` 边取，直到够 100 个；`CodeModel::declarations` 多一个 `wanted`，不合用的不占 400 个名额。
- `CompletionText::package`：Java 没写访问修饰符的（接口成员除外），别的包看不到。`class_stub` 按类文件的访问标志写 `public`，存根版本 7、索引缓存版本 15。
- 顺序固定：同分按名字，再按文件和行（以前随 HashMap 的顺序）。
- 实测（nowinandroid 抽样 549 处）：不带限定的 p90 54 → 32 ms；中位数 14 → 12 ms；`x.` 后 p90 8.8 → 7.6 ms。第一次用到 `_Arrays.kt` 时仍要约 180 ms，是解析这一个文件的时间。
