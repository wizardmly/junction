---
id: focus-from-toolbar
title: 主菜单、分支弹窗关掉后，点工具栏空白处后，键盘还在编辑器
features: "窗口与布局：工具窗口"
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/focus-from-toolbar
pr: 769
claimed: 2026-12-25
files: src/ui/workspace/mod.rs、src/ui/workspace/chrome.rs、src/ui/workspace/panels.rs、src/domain/keymap.rs、src/ui/branches_popup.rs
---

## 要做什么

接着 focus-back-to-editor：主菜单（☰）、分支弹窗按 Escape 关掉后，打字还是进不了编辑器；
点一下顶栏、侧边条、状态栏的空白处也会丢焦点。IntelliJ 里这些都不影响编辑器的焦点。

## 进度

### 2026-12-25

- 认领。
- `Workspace` 订阅自己的焦点（`cx.on_focus`）：菜单（`action_context` 是整个窗口）关掉后把焦点还给窗口时，转给 `focus_center`。打开的是图片时编辑器拿不到焦点（`unfocusable` 记住它），焦点留在窗口上，免得来回转。
- 顶栏、侧边条、状态栏 `on_any_mouse_down(keep_focus)`：点空白处不动焦点。
- 顺带修：`Ctrl+Shift+``（分支弹窗）、`Alt+Shift+C`（Recent Changes）以前按了没反应：IntelliJ 把它们写在动作的 XML 里，不在 keymap 文件里，套用内置 keymap 时就被去掉了。`BundledKeymaps::load` 补上；macOS 上 IntelliJ 去掉了 Git.Branches 的快捷键，照做。和 IntelliJ 的动作 XML 逐个对过，表里其他动作不缺。
- 分支弹窗用键盘打开时，搜索框没有焦点，打字不筛选：popover 直接 `track_focus` 搜索框。
- Linux 窗口里试过：主菜单、分支弹窗、设备下拉、点顶栏 / 侧边条 / 状态栏空白处、图片文件、Change Signature、Rename、提交后。

发现但没做（另开任务）：

- Find Usages 出结果后 IntelliJ 会激活 Find 窗口，用方向键选、Enter / F4 打开；我们的焦点留在编辑器，Find 窗口也不能用键盘选。
