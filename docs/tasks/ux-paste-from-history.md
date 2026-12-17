---
id: ux-paste-from-history
title: Paste from History…（Ctrl+Shift+V），剪贴板历史和 Choose Content to Paste 弹窗
features: [M9]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-paste-from-history
pr:
claimed: 2026-12-17
files: [src/domain/clipboard_history.rs, src/ui/clipboard_history.rs, src/ui/file_editor/editing.rs, src/ui/file_editor.rs, src/ui/keymap.rs, src/ui/workspace/menu.rs]
---

## 要做什么

IntelliJ 的 `PasteMultiple`（Paste from History…，$default 键 Ctrl+Shift+V / Ctrl+Shift+Insert，在 Edit › Paste 组和编辑器右键 Copy / Paste Special 里）：`PasteFromHistoryAction` 打开 `ContentChooser`（标题 Choose Content to Paste），列出剪贴板历史（`CopyPasteManagerWithHistory`：新的在上，相同文字挪到最上面不重复，最多 100 条；打开时系统剪贴板和最上面那条不同就先加进去），下面预览选中的内容；↑↓ 选、Enter / 双击粘贴、1–9 / 0 直接选第几条粘贴、Delete 删掉、打字过滤，可以多选（按列表顺序用换行连起来）；按钮 Paste / Paste as Plain Text / Cancel。选一条时把它挪到历史最上面并放到剪贴板，多选时连起来的文字作为新的一条。Junction 现在没有剪贴板历史。

## 进度
