---
id: fix-windows-jdk-fixtures
title: 修复 Windows 上阻塞性能回归验证的两个 JDK 测试样本
features: 第 23 节
status: claimed
owner: Codex / Jake
branch: task/fix-windows-jdk-fixtures
pr:
claimed: 2026-12-13
files: src/infra/jdk_discovery.rs、src/infra/jdk_download.rs（仅测试模块）
---

## 要做什么

性能迭代的本机全量回归在基线与优化后都失败。修正测试构造的 Java properties 字符串和归档内的启动器名，保留全部断言，不改生产行为。

## 进度
