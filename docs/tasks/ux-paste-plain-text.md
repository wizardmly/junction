---
id: ux-paste-plain-text
title: Paste as Plain Text（Ctrl+Alt+Shift+V），粘贴时不调缩进、不加 import
features: [M9]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-paste-plain-text
pr: 641
claimed: 2026-12-17
files: [vendor/gpui-base/src/input/base/state.rs, src/ui/editing.rs, src/ui/file_editor.rs, src/ui/keymap.rs, src/ui/workspace/menu.rs]
---

## 要做什么

IntelliJ 的 `EditorPasteSimple`（Paste as Plain Text，$default 键 Ctrl+Alt+Shift+V，在 Edit › Copy / Paste Special 和编辑器右键的 Copy / Paste Special 里）：`SimplePasteAction` 走 `BasePasteHandler` → `EditorCopyPasteHelper.pasteTransferable`，照常处理多光标和整行粘贴，但不跑 `CopyPastePostProcessor`，所以不调缩进、不加 import。Junction 现在只有 Ctrl+V，Java / Kotlin 里多行粘贴一定按 Reformat on paste 调整，没有办法原样粘贴。

## 进度

- 2026-12-17：做完。
  - vendor `InputBaseState::paste_plain`（Junction 标记）：和 `paste` 共用 `paste_clipboard(plain, …)`，`insert_clipboard` 多了 `plain` 参数，`plain` 时不用 `paste_hook`，其余（多光标分行、整行粘贴、web 上的异步读剪贴板）不变。vendor 测试 `test_paste_plain_skips_the_paste_hook`。
  - `editing::PastePlain`，绑在 INPUT 上下文：Ctrl+Alt+Shift+V（macOS ⌘⌥⇧V，IntelliJ 的 Mac keymap 没有单独绑，继承 $default 的 control→meta）；`FileEditor::paste_plain` 只读文件给提示。
  - Edit 菜单 Paste 后面加一项；编辑器右键 Copy / Paste Special 里加一项（只读文件不加）；keymap 表 `EditorPasteSimple`。
  - Linux Xvfb 实测：.kt 里同一段多行文字 Ctrl+V 按缩进规则调整，Ctrl+Alt+Shift+V 原样，Ctrl+Z 一次撤销。
  - 没做：IntelliJ Edit 菜单里的 Paste ▸ 子菜单形式、Paste from History…（`PasteMultiple`）。
