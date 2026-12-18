---
id: lookup-selection-colors
title: 补全列表的选中色和匹配字母标蓝
features: [M7]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/lookup-selection-colors
pr: 665
claimed: 2026-12-18
files: [vendor/gpui-component/src/input/popovers/completion_menu.rs, vendor/gpui-component/src/input/popovers/code_action_menu.rs]
---

## 要做什么

补全列表选中行用的是 gpui-component 的 `tokens.accent`（Junction 没设，是很淡的灰），文字用 `accent_foreground`（白），暗色下几乎
看不出选中行，亮色下白字看不清。AS（新 UI）是 `CompletionPopup.selectionBackground`，主题里由 `*.selectionBackground` 给出：
暗色 Blue2 #2E436E、亮色 Blue11 #D4E2FF，文字颜色不变（`LookupCellRenderer`）。匹配字母一律标前 N 个字母，驼峰匹配时标错。

## 进度

### 2026-12-18

- 补全列表和代码动作列表：选中行 `list_active`（Junction 的 `theme::apply` 里就是 `Palette.selection` = #2E436E / #D4E2FF），
  悬停 `list_hover`，选中时不再改文字颜色。
- `matched_fragments(query, label)`：和 `domain::completion::match_score` 同样的前缀 / 驼峰匹配，返回匹配到的字节区间，相邻的合并；
  匹配不上时退回以前的“前 N 个字母”。
- vendor 里的测试 `typed_letters_are_marked_where_they_matched` 不在根目录 `cargo test` 里跑（gpui-component 自己的测试目前编译不过）。
- 没做：`LookupFocusDegree.SEMI_FOCUSED` 时的灰色选中（`CompletionPopup.selectionInactiveBackground`），Junction 的补全没有半聚焦状态。
