---
id: perf-replace-selected
title: 性能：只替换选中行时一次扫描匹配和行号
features: 第 12 节
status: done
owner: Codex / Jake
branch: task/perf-replace-selected
pr: 555
claimed: 2026-12-13
files: src/index/text_search.rs（replace 部分）、src/ui/find_popup.rs、src/ui/find_view.rs
---

## 要做什么

弹窗和 Find 工具窗口替换选中行时，每次命中从文件开头重算行号，再搜索全文并线性检查匹配偏移。验证用有序匹配增量计算行号，只替换用户指定行。保留上下文筛选、正则分组、跨行匹配、未选中内容及替换全部行为。

## 进度

- 2026-12-13：原来两个界面都先逐个命中从头数换行，收集选中偏移，再搜索一次、逐个查偏移数组。`text_search::replace_lines` 按原文匹配的起点增量数换行，弹窗按行号、Find 窗口按现有行号集合筛选。`replace` 接收起点判断函数，正则替换模板只解析一次。跨行匹配仍按首行决定是否替换，替换文本里的换行不影响后面的判断。
- Windows GNU release，模拟每行 `    foo(foo) // foo`，每行三处，交替各 7 次比较新旧结果与中位数（毫秒，不计读写和界面）。200 行隔行选择 0.449 → 0.029，2000 行只选最后一行 39.324 → 0.356，2000 行隔行选择 38.610 → 0.333，5000 行隔行选择 244.370 → 0.756。126 组正则、上下文和行号选择对照一致。
- 新增 `selected_lines_use_original_match_starts` 和 `bench_replace_selected`。与 #551–#554 合并到本地验证工作树，Windows GNU 全量回归 1022 通过、0 失败、24 忽略。未改读写或重载流程。
