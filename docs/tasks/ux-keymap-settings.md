---
id: ux-keymap-settings
title: Settings › Keymap 照 Android Studio：多个预设 keymap、动作树、复制 / 改名 / 删除、加 / 删 / 重置快捷键
features: [Keymap 页]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: claude/project-thread-ylx3uw
pr: 399
claimed: 2026-12-08
files: [src/domain/keymap.rs, src/ui/keymap.rs, src/ui/keymap_page.rs, src/ui/settings_dialog.rs, assets/keymaps/, src/ui/workspace/empty_editor.rs, src/ui/workspace/search.rs]
---

## 要做什么

Megan：“复刻 Android Studio 的 keymap 设置，以及配置界面和方式。默认配置与 Android Studio 配置一致，并支持多种配置选择”，并“持续优化 keymap 体验，直到与 Android Studio 的一致”。

对照：IntelliJ `KeymapPanel`、`KeymapSchemeManager`（改内置 keymap 先建副本 “X copy”）、`DefaultKeymap`（哪些 keymap 在哪个系统显示、默认 keymap、显示名）、`KeymapImpl.getParentShortcuts` 和 `MacOSDefaultKeymap`（继承与 Ctrl / Meta 互换），keymap 文件在 `platform/platform-resources/src/keymaps`。

## 进度

- 2026-12-08：第一版。
  - `assets/keymaps/*.xml`：IntelliJ 原始 keymap 文件（来源和许可见 `assets/keymaps/NOTICE.md`；Eclipse、NetBeans、Visual Studio 在 master 上已移到插件，取的是 idea/223.8836.41 标签的版本）。
  - `domain::keymap`：解析 XML（roxmltree），`BundledKeymaps::shortcuts` 按 IntelliJ 规则继承；`KeymapSettings`（用户 keymap：名字、父 keymap、改过的动作）及其 duplicate / rename / delete / copy_name / 文本格式；`is_shown`、`default_keymap`、`presentable_name`、`ordered` 照 `DefaultKeymap` / `keymapComparator`。
  - `ui::keymap`：`ENTRIES` 每项带树里的目录和 IntelliJ 动作 id（`ij`，空表示 IntelliJ keymap 不管、沿用代码里的键）；`init` 记下代码里绑的键和上下文（一个动作可能绑在几个上下文里，都会重绑），读 `keymaps.conf`，把旧 `keymap.conf` 转成默认 keymap 的副本；`apply` 按 keymap 解绑旧键、绑新键并保存。`first_shortcut` / `labels_by_name` 给空编辑区提示和 Find Action 用。
  - `ui::keymap_page::KeymapPage`：设置页本体，`settings_dialog.rs` 只持有它、Apply 时调 `apply`、Enter 在改名框里时由 `take_enter` 接走。
  - 坑：GPUI 的快捷键字符串修饰键顺序是 ctrl、alt、cmd、shift（`Keystroke::unparse`），比较前都过一遍 `keymap::normalize`。设置对话框的 Enter 会触发 OK，内嵌输入框要在 `on_ok` 里先拦。
  - 剩下（另建任务 ux-keymap-mouse-abbrev-quicklists）：鼠标快捷键、Abbreviation、Quick Lists；AS 自有动作（Logcat、Device Manager、Apply Changes 等）在 AS 里有自己的默认键，其他 keymap 下目前沿用 Junction 内置的键；主菜单之外各工具窗口内部的键（Log、Commit 等）不在 Keymap 页里。
- 2026-12-08：编辑器基础动作接入 keymap。
  - `ENTRIES` 加了 vendor 输入框（上下文 `Input`，所有文本框共用）的动作：Editor Actions 下的光标移动、带选择的移动、Page Up / Down、Backspace、Delete to Word Start / End、Unindent、Clone Caret Above / Below；Main Menu › Edit 下的 Undo、Redo、Cut、Copy、Paste、Delete、Select All，对应 IntelliJ 的 `EditorLeft`、`EditorLineStart`、`$Copy`、`$Undo` 等。
  - 没对上 IntelliJ 的保持代码里的键（`ij` 为空）：Clone Caret（IntelliJ 默认是双击 Ctrl 加方向键，没有普通快捷键）、Delete（macOS keymap 的 `$Delete` 含 Backspace，照搬会让退格变成向后删）。Tab、Esc、Enter 不列（Emacs keymap 清空了 `EditorTab`，照搬会让 Tab 失效）。
  - Xvfb 实测：切到 Emacs 后文本框里 Ctrl+B 左移光标。
