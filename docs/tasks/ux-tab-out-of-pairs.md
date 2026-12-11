---
id: ux-tab-out-of-pairs
title: 自动补上的右括号 / 引号前按 Tab 跳出去
features: 基本编辑操作；设置（Smart Keys 页）
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-tab-out-of-pairs
pr: 499
claimed: 2026-12-11
files:
  - vendor/gpui-base/src/input/base/state.rs
  - vendor/gpui-base/src/input/editor/auto_close.rs
  - vendor/gpui-base/src/input/editor/indent.rs
  - src/settings.rs
  - src/ui/settings_dialog.rs
  - src/ui/file_editor.rs
---

## 要做什么

AS 里输入 `foo("bar` 时编辑器补上 `")`，光标停在 `bar` 后面，这时按 Tab 会跳过补上的 `"`，再按跳过 `)`（Smart Keys 的 “Jump outside closing bracket/quote with Tab when typing”，默认开）。Junction 按 Tab 会插入缩进。照 IntelliJ 的 `BraceOrQuoteOutAction` / `TabOutScopesTracker` 实现，并在 Smart Keys 页加开关。

## 进度

- 2026-12-11：完成。
  - vendor 编辑器本来就记着自动补上的括号对（`AutoClosedPairs`，打字跨过右括号、退格成对删除都靠它），加 `closer_end_at(cursor)`；`InputBaseState::tab_out_target` 在代码编辑器、单光标、没有选区、光标正好在补上的右半边前面时给出它的末尾；`indent_inline`（Tab）先试它，跳过去就不缩进（不进撤销历史）。
  - `set_tab_out`；设置 `DiffSettings::tab_out`（`diff_tab_out=`，默认 true），Smart Keys 页加 “Jump outside closing bracket/quote with Tab when typing”，`apply_smart_keys` 应用。
  - 测试：vendor 的 `test_tab_out_of_an_inserted_pair`（补上的跳出去、原有的照常缩进、关掉后照常缩进），vendor 的 auto_close 相关测试照过；全量 988 通过；Linux Xvfb 实测 Main.kt：输入 `foo("bar` 后 Tab、`X`、Tab、`Y` 得 `foo("bar"X)Y`。
  - 和 IntelliJ 的差别：IntelliJ 的 scope 在光标离开后别处有改动时就清掉，Junction 的括号对记录只在这对括号本身被改动时清掉。
