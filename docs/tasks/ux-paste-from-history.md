---
id: ux-paste-from-history
title: Paste from History…（Ctrl+Shift+V），剪贴板历史和 Choose Content to Paste 弹窗
features: [M9]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-paste-from-history
pr: 642
claimed: 2026-12-17
files: [src/domain/clipboard_history.rs, src/ui/clipboard_history.rs, src/ui/file_editor/editing.rs, src/ui/file_editor.rs, src/ui/keymap.rs, src/ui/workspace/menu.rs]
---

## 要做什么

IntelliJ 的 `PasteMultiple`（Paste from History…，$default 键 Ctrl+Shift+V / Ctrl+Shift+Insert，在 Edit › Paste 组和编辑器右键 Copy / Paste Special 里）：`PasteFromHistoryAction` 打开 `ContentChooser`（标题 Choose Content to Paste），列出剪贴板历史（`CopyPasteManagerWithHistory`：新的在上，相同文字挪到最上面不重复，最多 100 条；打开时系统剪贴板和最上面那条不同就先加进去），下面预览选中的内容；↑↓ 选、Enter / 双击粘贴、1–9 / 0 直接选第几条粘贴、Delete 删掉、打字过滤，可以多选（按列表顺序用换行连起来）；按钮 Paste / Paste as Plain Text / Cancel。选一条时把它挪到历史最上面并放到剪贴板，多选时连起来的文字作为新的一条。Junction 现在没有剪贴板历史。

## 进度

- 2026-12-18：做完。
  - `domain::clipboard_history`：`ClipboardHistory`（`record` 新的放最上、已有的挪上去，`sync` 打开时并入系统剪贴板，`remove`，上限 `MAX_ITEMS` 100 / `MAX_BYTES` 10 MB）、`short_text`（`ContentChooser.Item.getShortText`：前 N 个字符加 "..."，换行成 ⏎）、`filter`。
  - `ui::clipboard_history`：全局 `History`；`init` 用 `observe_keystrokes` 在名字以 Copy / Cut 开头的动作执行后读剪贴板记下来（gpui 的剪贴板写入不能挂钩子，菜单里点的复制要到下次打开弹窗时才并入）；`open(paste, …)` 打开 Choose Content to Paste（`Chooser` 视图：过滤、多选、预览、数字键、Delete）。
  - vendor `InputBaseState::paste_clipboard(plain, …)` 改成 pub，弹窗确认后由编辑器照 Ctrl+V / Paste as Plain Text 粘贴（多光标、整行粘贴、Reformat on paste 都照旧）。
  - `editing::PasteFromHistory`：Ctrl+Shift+V、Ctrl+Shift+Insert（macOS ⌘⇧V、⌘⇧Insert），Edit 菜单、右键 Copy / Paste Special、keymap 表 `PasteMultiple`。
  - Linux Xvfb 实测：Clip.txt 里复制两次，Paste.kt 里 Ctrl+Shift+V 列出两条，↓ Enter 粘贴并调缩进；再打开时刚粘的在最上面，打字 “a >” 过滤后 Enter 粘贴。
  - 没做：历史跨重启保存、菜单复制的实时记录、SpeedSearch 模糊匹配、Esc 先清过滤、列表上的删除按钮、Project 视图 / 输入框等非代码编辑器里的 Paste from History。
