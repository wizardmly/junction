---
id: ux-usages-progress
title: Find Usages 显示进度，关掉标签就停
features: 第 11 节
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-usages-progress
pr: 797
claimed: 2026-12-26
files: src/ui/find_view.rs, src/index/nav.rs, src/index/service.rs
---

## 要做什么

常见方法名的 Find Usages 要几秒，期间只有 “Searching…”；关掉标签后线程还在跑。IntelliJ 有进度条，可以停。

## 进度

- 2026-12-26：做完。`nav::SearchProgress`（done / total / cancelled）由 `retain_same` 更新；`CodeIndex::usages_reporting`；`FindTab` 持有的 `CancelOnDrop` 在标签丢掉时置 cancelled。剩下：结果边找边列出（要把 `usages()` 的后处理改成按文件流式，改动较大）。
