---
id: ux-double-ctrl-clone-caret
title: 双击 Ctrl 后按住 + ↑/↓ 克隆光标（IntelliJ 的 ModifierKeyDoubleClickHandler）
features: 编辑器 › 多光标
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-double-ctrl-clone-caret
pr: 529
claimed: 2026-12-12
files: src/ui/file_editor/double_modifier.rs, src/ui/file_editor.rs
---

## 要做什么

IntelliJ 默认 keymap 里 Clone Caret Above / Below 没有普通快捷键，靠 `ModifierKeyDoubleClickHandler`：
Win/Linux 快速按两下 Ctrl（mac 是 Option），第二下不松开，再按 ↑ / ↓ 就在上 / 下一行加光标，
按住不放可以连续加。同一手势下 ← / → 是 Left / Right with Selection，Home / End 是选到行首 / 行尾。
Junction 现在没有这个手势，Ctrl+↑/↓ 只会滚动。

## 进度

- 2026-12-12：做完。`src/ui/file_editor/double_modifier.rs`：`Gesture` 照 IntelliJ `Dispatcher` 的 firstPressed → firstReleased → secondPressed 状态机（间隔超过 300ms 重来，按了别的修饰键或别的键也重来），FileEditor 根元素的 `on_modifiers_changed` 喂修饰键变化；`FileEditor::watch_double_modifier` 用 `cx.intercept_keystrokes` 在键绑定之前拿按键（不然 Ctrl+↑/↓ 先被 Scroll Up / Down 吃掉），只在这个编辑器有焦点时生效，把 ↑ ↓ ← → Home End 派发成 `AddCursorAbove` / `AddCursorBelow` / `SelectLeft` / `SelectRight` / `SelectToStartOfLine` / `SelectToEndOfLine`。单元测试 3 个。
- 坑：Xvfb 没有窗口管理器时 X11 收不到 FocusIn，gpui 的 `keyboard_focused_window` 是空的，`ModifiersChanged` 事件根本不派发（双击 Shift 的 Search Everywhere 同理）。实测前先 `xdotool windowfocus <窗口>`。
- Linux Xvfb 实测：`System.out.println` 三行，双击 Ctrl 按住 ↓ 两次，输入 `Z` 三行都插入。没做：IntelliJ 双击 Ctrl 本身是 Run Anything（Junction 没有这个功能）。
