---
id: ux-menu-first-shortcut
title: 菜单里显示 keymap 的第一个快捷键
features: [M9]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-menu-first-shortcut
pr: 648
claimed: 2026-12-18
files: [vendor/gpui-component/src/kbd.rs, vendor/gpui-component/src/menu/popup_menu.rs, vendor/gpui-component/src/tooltip.rs, src/ui/keymap.rs]
---

## 要做什么

编辑器右键菜单的 Paste 显示 Shift+Insert，IntelliJ 显示 Ctrl+V：IntelliJ 的菜单显示动作在 keymap 里的第一个快捷键，
GPUI 的弹出菜单显示最后注册（优先级最高）的那个。让弹出菜单按 keymap 的顺序取第一个当前可用的快捷键。

## 进度

- 2026-12-18：做完。
  - 原因：GPUI 的 `PopupMenu::render_key_binding` / `Tooltip` 用 `highest_precedence_binding_for_action*`，同一个动作有几个快捷键时显示最后注册的（Paste 的 Shift+Insert、Paste from History 的 Ctrl+Shift+Insert）；IntelliJ 菜单显示 keymap 里的第一个。
  - vendor/gpui-component `kbd.rs`：新 Global `ShortcutOrder`（按动作名给出 keymap 里快捷键的顺序），`Kbd::preferred_binding_for_action_in` / `preferred_global_binding_for_action` / `preferred_binding_for_action`：在这个位置能用的绑定里按这个顺序取第一个（两边都先 `Keystroke::parse` 再 `unparse` 统一写法），没有设置或都对不上时退回原来的最高优先级。`popup_menu.rs`、`tooltip.rs` 改用它们。
  - `keymap::init` 设置 `ShortcutOrder`：取 `Keymap.current`（当前 keymap 解析出的快捷键，顺序同 IntelliJ 的 XML）。
  - 只影响显示，不改绑定和按键分派。主菜单的编辑器命令本来就用 `keymap::first_shortcut`。
  - 测试：cargo test 1110 通过；gpui-component 单独跑不了测试（vendored 时没带 assets），所以没加单测；Linux Xvfb 实测右键菜单：Cut Ctrl+X、Copy Ctrl+C、Paste Ctrl+V、Paste from History… Ctrl+Shift+V。
