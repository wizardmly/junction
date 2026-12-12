---
id: ux-alt-shift-click-caret
title: 鼠标加光标和块选照 IntelliJ 默认键：Alt+Shift+点击加 / 删光标，Alt+拖动块选
features: 编辑器 › 多光标
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-alt-shift-click-caret
pr:
claimed: 2026-12-12
files: vendor/gpui-base/src/input/base/state.rs, vendor/gpui-base/src/input/base/cursor.rs, docs/FEATURES.md
---

## 要做什么

IntelliJ 默认键盘映射（`$default.xml`）：`EditorAddOrRemoveCaret` 是 Alt+Shift+左键，`EditorCreateRectangularSelectionOnMouseDrag` 是 Alt+左键拖动，`EditorAddRectangularSelectionOnMouseDrag` 是 Ctrl+Alt+Shift+左键拖动。现在 Junction 反过来：Alt+点击加光标、Alt+Shift+拖动块选。照 `EditorImpl` 的鼠标处理改：

- Alt+Shift+点击：点在已有光标上就删掉它（只剩一个时不删），否则在那里加一个光标并成为主光标；加完接着拖动是给新光标拉选区，删光标后的拖动不理。
- Alt+拖动：块选（不拖时等于普通点击）。
- Ctrl+Alt+Shift+拖动：加一个光标并从它拉出块选，原来的光标保留。

## 进度
