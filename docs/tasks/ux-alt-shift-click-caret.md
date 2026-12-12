---
id: ux-alt-shift-click-caret
title: 鼠标加光标和块选照 IntelliJ 默认键：Alt+Shift+点击加 / 删光标，Alt+拖动块选
features: 编辑器 › 多光标
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-alt-shift-click-caret
pr: 528
claimed: 2026-12-12
files: vendor/gpui-base/src/input/base/state.rs, vendor/gpui-base/src/input/base/cursor.rs, docs/FEATURES.md
---

## 要做什么

IntelliJ 默认键盘映射（`$default.xml`）：`EditorAddOrRemoveCaret` 是 Alt+Shift+左键，`EditorCreateRectangularSelectionOnMouseDrag` 是 Alt+左键拖动，`EditorAddRectangularSelectionOnMouseDrag` 是 Ctrl+Alt+Shift+左键拖动。现在 Junction 反过来：Alt+点击加光标、Alt+Shift+拖动块选。照 `EditorImpl` 的鼠标处理改：

- Alt+Shift+点击：点在已有光标上就删掉它（只剩一个时不删），否则在那里加一个光标并成为主光标；加完接着拖动是给新光标拉选区，删光标后的拖动不理。
- Alt+拖动：块选（不拖时等于普通点击）。
- Ctrl+Alt+Shift+拖动：加一个光标并从它拉出块选，原来的光标保留。

## 进度
- 2026-12-12：做完。
  - vendor `on_mouse_down`：Alt+Shift（可带 Ctrl）走新的 `toggle_cursor_at`：已有光标在那里就删（只剩一个不删，`Selections::remove`），否则加一个并放到最前面成为主光标（`Selections::add_primary`），加了才把 `selecting` 置上让拖动给新光标拉选区；带 Ctrl 时记下按下前的选区到 `column_add_base`，拖动时 `build_columnar_rows` 把块选加在它们后面再合并重叠。Alt 不带 Shift 走原来的块选锚点分支（`move_to` + `column_select_start`）。
  - 原来的 `add_cursor_at` 只剩 vendor 测试在用，改成 `#[cfg(test)]`。
  - Linux Xvfb 实测：两行 `System.out.println(…)`，第一行点一下、第二行 Alt+Shift+点击后输入 `Z` 两行都改；再 Alt+Shift+点击第二行的光标后输入 `Y` 只改第一行；Alt+拖过两行选出 `System` 两块。全部测试 1009 过。
  - 剩下：中键拖动块选（IntelliJ 的 button2；Linux 上中键还管粘贴主选区，先不动）、Alt+Shift+双击加选一个词。
