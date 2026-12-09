---
id: ux-usages-every-occurrence
title: 体验：Find Usages 列出一行里的每一处用处
features: "Find Usages"
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-usages-every-occurrence
pr: 440
claimed: 2026-12-09
files:
  - src/index/nav.rs
---

## 要做什么

Find Usages 用 `git grep --column` 找候选，它每行只报第一处，所以 `foo(foo)`、`a.name = b.name` 这种一行两处的只算一条用处；第一处如果是注释、字符串或者别的同名符号，第二处真正的用处就丢了。IntelliJ 每处引用都算一条用处（同一行合成一行显示，计数按处算）。

## 进度

