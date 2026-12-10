---
id: ux-column-mode-shift-click
title: 列选择模式里 Shift+点击扩展块（同 IntelliJ）
features: 自定义标题栏（Edit 菜单）
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-column-mode-shift-click
pr: 491
claimed: 2026-12-10
files: vendor/gpui-base/src/input/base/state.rs
---

## 要做什么

Edit › Column Selection Mode（任务 ux-column-selection-mode）打开后，拖动和 Shift+方向键选出矩形块，但 Shift+点击还是按普通方式从光标连续选到点击处。IntelliJ 在列选择模式里 Shift+点击（和 Shift+拖动）是把块从锚点扩到点击处；拖出来的块也能接着用 Shift+方向键伸缩。

## 进度

- 2026-12-10：
  - 列选择模式下 `on_mouse_down` 里 Shift+点击（不按 Alt）：锚点取 `column_block_ends`（当前块是上次建的就用它的锚点，否则是光标），经 `columnar_point_at` 换回 `ColumnarPoint` 作为 `column_select_start`，再建到点击处的块；接着拖动照样伸缩。
  - `build_columnar_selection` 在列选择模式下把这次的锚点和头记进 `column_keys`，所以拖出来、Shift+点击出来的块都能接着用 Shift+方向键伸缩；`grow_column_block` 改用同一个 `column_block_ends`。
  - Linux Xvfb 实测（cols.txt）：点第 1 行行首、Shift+点第 3 行第 5 列、再 Shift+→↓，输入 X 后 1–4 行的前 6 列都换成 X；拖出 2 行 × 2 列再 Shift+↓，输入 Y 换掉 1–3 行的前 2 列。Xvfb 里选区底色看不出来（Select All 也一样），靠输入结果判断。
  - 没做：光标越过行尾的虚拟空格（块里短行的光标停在行尾）。
