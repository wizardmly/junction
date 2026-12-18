---
id: ux-find-word-at-caret
title: Find Word at Caret（Ctrl+F3 / Ctrl+Shift+F3）
features: [M9]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-find-word-at-caret
pr: 645
claimed: 2026-12-18
files: [src/domain/find_word.rs, src/ui/file_editor/editing.rs, src/ui/file_editor.rs, src/ui/keymap.rs]
---

## 要做什么

IntelliJ 的 `FindWordAtCaret` / `FindPrevWordAtCaret`（$default 键 Ctrl+F3 / Ctrl+Shift+F3，macOS 没有默认键）：`FindUtil.findWordAtCaret` 取选区，没有选区时取光标处的标识符（`isJavaIdentifierPart`），区分大小写、不限整词地从光标往下（往上）找下一处，选中它并把光标放到末尾；查找栏开着时把它的文字换成这个词，之后 F3 / Shift+F3 接着找；找不到时在光标下提示 `"xxx" not found`，上面还有的话加 “press F3 to search from the top”。Junction 现在没有。

## 进度

- 2026-12-18：做完。
  - `domain::find_word`：`word_at_caret`（`getWordAtCaret`）、`find`（往下：从光标起第一个开始于光标及之后的匹配；往上：最后一个结束于起点及之前的匹配，有选区时从选区开头算；找不到时 `wraps` 表示文件里别处有）。2 个测试。
  - `FileEditor::find_word`（editing.rs）：查找栏开着时 `FindBar::show(false, Some(word))` 换文字再把焦点放回编辑器；找到用 `set_selected_range` 选中；找不到推一条 `Notification::info`，文字照 FindBundle 的 `find.search.string.not.found.message` / `find.search.again.from.top.hotkey.message`，快捷键取 keymap 里 Find Next / Find Previous 的第一个。
  - `editing::FindWordAtCaret` / `FindPrevWordAtCaret`：Windows / Linux 绑 ctrl-f3 / ctrl-shift-f3（INPUT），macOS 不绑；keymap 表名字照 ActionsBundle（Next / Previous Occurrence of the Word at Caret）。
  - Linux Xvfb 实测：Find.kt 里 `count` 上按 Ctrl+F3 依次到第 3、4 行，再按提示 “"count" not found, press F3 to search from the top”，Ctrl+Shift+F3 回到第 3 行。
  - 没做：光标下的提示气泡、找到后的 CENTER_DOWN / CENTER_UP 滚动方式（现在是普通滚到可见）。
