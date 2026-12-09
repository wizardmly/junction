---
id: ux-usage-row-highlight
title: 体验：Find Usages 结果行只高亮真正的用处，同一行的用处合成一行
features: "Find Usages"
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-usage-row-highlight
pr: 436
claimed: 2026-12-09
files:
  - src/ui/find_view.rs
  - src/index/nav.rs
---

## 要做什么

Find 工具窗口的用处行把这一行里所有同名的词都标亮了：`deepLinkKey = deepLinkKey` 两边都亮，`foo() // calls foo` 注释里的也亮。IntelliJ 的 UsageView 只标这条用处本身的范围；同一行有几条用处时合成一行（Merge usages on the same line），每条都标出来。

## 进度

