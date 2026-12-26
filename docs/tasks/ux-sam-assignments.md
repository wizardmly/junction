---
id: ux-sam-assignments
title: "Go to Implementation 列出赋值的 lambda 和方法引用"
features: ["Go to Implementation 列出 lambda"]
status: claimed
owner: "Claude Sonnet 5.6 / Megan"
branch: task/ux-sam-assignments
pr:
claimed: 2026-12-26
files: [src/index/sam.rs, docs/FEATURES.md]
---

# 赋值的 lambda 和方法引用

## 问题

函数式接口的 Go to Implementation 漏掉 `listener = { … }` 和传入 / 赋给它的 `::handle`。
IntelliJ 都列。

## 进度
