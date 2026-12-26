---
id: ux-sam-assignments
title: "Go to Implementation 列出赋值的 lambda 和方法引用"
features: ["Go to Implementation 列出 lambda"]
status: done
owner: "Claude Sonnet 5.6 / Megan"
branch: task/ux-sam-assignments
pr: 802
claimed: 2026-12-26
files: [src/index/sam.rs, docs/FEATURES.md]
---

# 赋值的 lambda 和方法引用

## 问题

函数式接口的 Go to Implementation 漏掉 `listener = { … }` 和传入 / 赋给它的 `::handle`。
IntelliJ 都列。

## 进度

- 2026-12-26：`sam.rs` 加 `assignee` / `holds` / `holding`（同名属性类型不一致时不算），
  `callable_reference` / `method_reference` 和 `this::x`（语法树里是 `navigation_expression`）按
  lambda 同样的位置判断。只有单测，没做界面实测。
