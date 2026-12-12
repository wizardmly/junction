---
id: ux-double-ctrl-clone-caret
title: 双击 Ctrl 后按住 + ↑/↓ 克隆光标（IntelliJ 的 ModifierKeyDoubleClickHandler）
features: 编辑器 › 多光标
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-double-ctrl-clone-caret
pr:
claimed: 2026-12-12
files: src/ui/file_editor/double_modifier.rs, src/ui/file_editor.rs
---

## 要做什么

IntelliJ 默认 keymap 里 Clone Caret Above / Below 没有普通快捷键，靠 `ModifierKeyDoubleClickHandler`：
Win/Linux 快速按两下 Ctrl（mac 是 Option），第二下不松开，再按 ↑ / ↓ 就在上 / 下一行加光标，
按住不放可以连续加。同一手势下 ← / → 是 Left / Right with Selection，Home / End 是选到行首 / 行尾。
Junction 现在没有这个手势，Ctrl+↑/↓ 只会滚动。

## 进度
