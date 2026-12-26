---
id: ux-usages-namesakes
title: 重命名 / Find Usages 方法时把同名类型的实现也算进来
features: 第 11 节
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-usages-namesakes
pr: 794
claimed: 2026-12-26
files: src/index/nav.rs, src/index/hierarchy.rs
---

## 要做什么

`SameSymbol` 按类的简单名判断覆盖关系：重命名 `Job.Factory.create` 会连 `View.Factory` 的实现一起改。

## 进度

- 2026-12-26：做完。`SameSymbol::related` 先按名字判断（便宜），成立时再用 `related_by_declaration` 按声明确认（`hierarchy::class_around`、`declarations_above`，每个类缓存一次；两边的类认不出时保持按名字的结果）。Signal-Android 抽查 7332 个方法：覆盖关系 3445 → 2620，没有新增，抽样看去掉的都是同名无关类型（`Factory`、各文件自己的 `Callbacks`、ViewHolder 的 `bind`、伴生 serializer）。直接对所有同名方法做声明判断会慢 12 倍，所以要保留先按名字过滤。
