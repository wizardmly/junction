---
id: lookup-position
title: 补全弹窗的位置照 IntelliJ：文字对齐前缀，下方放不下时放到行上方
features: [M7]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/lookup-position
pr: 660
claimed: 2026-12-18
files: [vendor/gpui-component/src/input/popovers/completion_menu.rs]
---

## 要做什么

照 IntelliJ 的 `LookupUi.calculatePosition`：

- 弹窗从前缀开头往左移一个“文字缩进”（图标和内边距），让候选项的文字正好在已经输入的前缀下面。
  现在弹窗左边在光标处，文字比前缀靠右一截；
- 编辑器下方放不下、上方空间更大时，弹窗放到当前行上面。现在是整体往上挪到窗口里，会盖住正在输入的那一行。

## 进度

### 2026-12-18

- `completion_menu.rs`：`origin(text_indent)` 用 `range_to_bounds` 量出光标在前缀开头之后多远，减去它和文字缩进
  （有种类图标时 2rem：弹窗 `p_1` + 条目 `p_1` + `size_4` 图标 + `gap_2`；没有时 0.5rem），不再加 4px 的上间距；
  `goes_above(height, below, above)`：放不下才放上方，且要上方更宽；上方时 `anchored` 用 `Anchor::BottomLeft`、位置是行顶。
  高度按 `(字号 + 0.5rem) × 候选数`（不超过最大高度）+ 0.5rem 估算。
- 测试：`the_lookup_goes_above_only_without_room_below`（vendor crate 的测试，根目录 `cargo test` 不跑，
  gpui-component 不是 workspace 成员也不能单独 `-p` 跑）；`cargo test` 1121 个全过，release 构建 11 个警告（没新增）。
- Linux Xvfb：放大截图量，候选项 `reset()` 的 `re` 和编辑器里的 `re` 同一列；第 36 行贴近窗口底部时弹窗下沿正好在这一行上沿。
- 没做：IntelliJ 放到上方时还会按空间缩短弹窗；这里靠 `snap_to_window_with_margin` 挪进窗口。

