---
id: lookup-width
title: 补全列表按最长的一项放宽
features: [M7]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/lookup-width
pr: 667
claimed: 2026-12-18
files: [vendor/gpui-component/src/input/popovers/completion_menu.rs]
---

## 要做什么

补全列表按 `set_item_to_measure_index` 量出来的那一项定宽，挑这一项时只算了 `label` 和 `detail`，没算 Junction 放在
`label_details` 里的参数（tail）和类型，于是 `s.` 的候选 `size` / `size()` / `use(Stat s)` 按 `size` 量宽，`use(Stat s)` 被截成 `use…`。
IntelliJ 的 lookup 按最宽的一项放宽，只有超过上限时才截 tail。

## 进度

### 2026-12-18

- `shown_len(item)`：名字 + tail + 类型（+ 间隔）+ detail 的字符数，`show` 挑最长项和文档弹窗估列表宽度都用它。
- vendor 测试 `the_longest_row_counts_its_parameters_and_type`（根目录 `cargo test` 不跑）。Xvfb 实测 `use(Stat s)` 完整显示。
