---
id: ux-usages-streaming
title: "Find Usages 边找边列出结果"
features: ["Find Usages（Alt+F7）"]
status: done
owner: "Claude Sonnet 5.6 / Megan"
branch: task/ux-usages-streaming
pr: 801
claimed: 2026-12-26
files: [src/index/nav.rs, src/ui/find_view.rs, docs/FEATURES.md]
---

# Find Usages 边找边列出结果

## 问题

`run` 这类常见名字在大工程上要查几秒，期间只有进度数字。IntelliJ 找到一处列一处。

## 进度

- 2026-12-26：`SearchProgress::found` 由 `retain_same` 按文件填入确认过的结果；`find_view.rs` 的
  `show_progress` 每 250 ms 取一次（第 3 次起），`replace_usages` 按（路径、行、列）保住选中和移除的行。
  边找边列只覆盖逐文件确认的那一步（耗时的部分）；XML、Java 属性写法等结果仍在最后一次给出。
