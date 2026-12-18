---
id: find-action-disabled
title: Find Action 的 Include disabled actions
features: [M8]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/find-action-disabled
pr: 662
claimed: 2026-12-18
files: [src/ui/search_everywhere.rs, src/ui/workspace/search.rs, src/ui/workspace/menu.rs]
---

## 要做什么

照 IntelliJ 的 `ActionSearchEverywhereContributor`：Actions 页 / Find Action 右上角有 “Include disabled actions” 勾选框，
默认只列可用的动作；勾上（或再按一次 Ctrl+Shift+A）后不可用的也列出、置灰；输入了内容却什么都没找到时自动勾上再搜一次
（`SearchEverywhereUI.searchFinished` 的 `autoSetEverywhere`）。现在没有打开的编辑器时编辑器动作直接不列，Code 组的动作
列出但点了没反应。

## 进度

### 2026-12-18

- `ActionEntry` 加 `enabled`；`workspace/search.rs` 里 Code 组在没有编辑器时 `enabled: false`，`menu.rs` 的 keymap 编辑器动作没有编辑器时以不执行的条目加进来。
- `SearchEverywhere` 加 `include_disabled`（每次打开重置），`toggle_non_project` 在 Actions 页切换它；`enabled_actions` 过滤，输入非空且匹配到的全是不可用动作时自动包含（勾选框随之显示勾上）。
- 不可用的名字用 `text_secondary` 置灰，`pick` 跳过。测试 `disabled_actions_are_listed_only_when_included_or_nothing_else_matches`。
- Xvfb：不开编辑器时搜 “join lines” 自动勾上并置灰显示 Join Lines，搜 “reformat” 同样。
