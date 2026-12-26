---
id: ux-usages-progress
title: Find Usages 显示进度，关掉标签就停
features: 第 11 节
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-usages-progress
pr:
claimed: 2026-12-26
files: src/ui/find_view.rs, src/index/nav.rs, src/index/service.rs
---

## 要做什么

常见方法名的 Find Usages 要几秒，期间只有 “Searching…”；关掉标签后线程还在跑。IntelliJ 有进度条，可以停。

## 进度
