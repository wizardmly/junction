---
id: ux-keymap-mouse-abbrev-quicklists
title: Keymap 页补齐 AS 的鼠标快捷键、Abbreviation、Quick Lists 和 AS 自有动作的默认键
features: [Keymap 页]
status: claimed
owner: Codex / Jake
branch: task/ux-keymap-mouse-abbrev-quicklists
pr:
claimed: 2026-12-13
files: [src/domain/keymap.rs, src/ui/keymap.rs, src/ui/keymap_page.rs, src/ui/workspace/search.rs, src/ui/search_everywhere.rs]
---

## 要做什么

接着 [ux-keymap-settings](ux-keymap-settings.md)（PR 399）做，目标是 Keymap 页和 Android Studio 一致：

- 鼠标快捷键：右键菜单 Add Mouse Shortcut，keymap XML 里的 `<mouse-shortcut>`（如 Ctrl+Click 跳到声明）解析并显示、可改。
- Add Abbreviation：给动作加 Find Action 里能搜到的缩写。
- Quick Lists：Settings 里新建 / 编辑 Quick List，并作为动作出现在 Keymap 树的 Quick Lists 目录下。
- AS 自有动作（Logcat、Device Manager、Apply Changes 等）在 AS 里的默认键，现在其他 keymap 下沿用 Junction 内置的键。
- 工具窗口内部的键（Log、Commit 等）是否进 Keymap 页，照 AS 定。

## 进度

- 2026-12-13：本次只做 Add Abbreviation、移除缩写、持久化和 Find Action / Actions 匹配。鼠标快捷键、Quick Lists、AS 自有动作及工具窗口按键另拆任务。
