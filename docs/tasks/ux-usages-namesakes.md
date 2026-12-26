---
id: ux-usages-namesakes
title: 重命名 / Find Usages 方法时把同名类型的实现也算进来
features: 第 11 节
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-usages-namesakes
pr:
claimed: 2026-12-26
files: src/index/nav.rs, src/index/hierarchy.rs
---

## 要做什么

`SameSymbol` 按类的简单名判断覆盖关系：重命名 `Job.Factory.create` 会连 `View.Factory` 的实现一起改。

## 进度
