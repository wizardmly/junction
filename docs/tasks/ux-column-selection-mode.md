---
id: ux-column-selection-mode
title: Edit › Column Selection Mode（列选择模式，同 IntelliJ）
features: 自定义标题栏（Edit 菜单）
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-column-selection-mode
pr: 489
claimed: 2026-12-10
files: vendor/gpui-base/src/input/base/state.rs, src/ui/file_editor/editing.rs, src/ui/workspace/menu.rs, src/ui/keymap.rs（几行）
---

## 要做什么

IntelliJ 的 Edit 菜单有 Column Selection Mode（`EditorToggleColumnMode`，Alt+Shift+Insert，macOS ⌘⇧8），打开后普通拖动和 Shift+方向键选出的是矩形块（每行一个光标和选区），菜单项前带勾。Junction 已经有 Alt+拖动的块选择，但没有这个开关。

## 进度

- 2026-12-10：
  - `InputBaseState::set_column_mode` / `column_mode`：打开后多行编辑器里的普通拖动（不按 Alt / Shift）直接走已有的块选择；Shift+←→↑↓ 走 `grow_column_block`：以第一次按键时的光标为锚点、按行列伸缩矩形块，锚点和当前头记在 `column_keys` 里，选区被别的操作改了就从光标重新开始；块的建法从 `build_columnar_selection` 抽成 `build_columnar_rows`，头所在那一行的选区排在第一个。
  - `editing::ToggleColumnMode`（Alt+Shift+Insert，macOS ⌘⇧8），Edit 菜单在 Select All 前加带勾的 Column Selection Mode，Keymap 页加 `EditorToggleColumnMode`。
  - 没做：光标越过行尾的虚拟空格（块里短行的选区停在行尾）、Shift+点击扩展块、按文件记住开关（现在每个编辑器各自记）。
  - Linux Xvfb 实测：Alt+Shift+Insert 后 Shift+↓↓ →→→ 选出 3 行 × 3 列，输入 X 每行都替换；菜单显示勾和快捷键。
