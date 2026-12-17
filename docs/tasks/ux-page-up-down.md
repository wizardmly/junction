---
id: ux-page-up-down
title: Page Up / Down 照 IntelliJ：视图翻一页、光标留在屏幕原位，加 Shift+PgUp / PgDn
features: [M9]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-page-up-down
pr:
claimed: 2026-12-17
files: [vendor/gpui-base/src/input/base/movement.rs, vendor/gpui-base/src/input/base/state.rs, src/ui/keymap.rs]
---

## 要做什么

对照 IntelliJ 的 `PageUpAction` / `PageDownAction` / `PageUpWithSelectionAction` / `PageDownWithSelectionAction`（`EditorActionUtil.moveCaretPageUp/Down`）：

- IntelliJ 按 PgUp / PgDn 时先把视图滚一页（可见的整行数，对齐到行顶，不超过文本末尾），再把光标移同样的行数，所以光标留在屏幕上原来的位置。Junction 只移光标，视图跟着光标滚，光标落到视图的上下边缘。
- Shift+PgUp / Shift+PgDn（`EditorPageUpWithSelection` / `EditorPageDownWithSelection`）在 IntelliJ 里按页扩展选区，列选择模式下按页扩展块。Junction 没绑这两个键，按了什么也不做，Keymap 页里也没有。

## 进度
