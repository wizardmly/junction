---
id: ux-overwrite-mode
title: Insert 键切换改写模式（Toggle Insert/Overwrite），块状光标
features: [M9]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-overwrite-mode
pr: 643
claimed: 2026-12-18
files: [vendor/gpui-base/src/input/base/state.rs, vendor/gpui-base/src/input/base/element.rs, src/ui/file_editor/editing.rs, src/ui/file_editor.rs, src/ui/keymap.rs]
---

## 要做什么

IntelliJ 的 `EditorToggleInsertState`（Toggle Insert/Overwrite，$default 键 Insert）：`ToggleInsertStateAction` 切换编辑器的 `isInsertMode`（每个编辑器各自记）。改写模式下打字走 `EditorModificationUtilEx.insertStringAtCaret(…, toProcessOverwriteMode = true)`：有选区先删选区，否则用输入的字符替换光标后同样多的字符，不越过行尾；`TypedHandler` 在改写模式下直接 `typeChar`，不做括号 / 引号配对等智能输入；粘贴不受影响。光标画成块状（`isInsertMode != isBlockCursor`）。Junction 现在 Insert 键什么都不做。

## 进度

- 2026-12-18：做完。
  - vendor `InputBaseState`：字段 `overwrite`，`toggle_overwrite` / `is_overwrite`；`replace_text_in_range` 开头在改写模式下（没有 IME 标记、不是 silent / 重放、多行输入框、输入里没有换行）走 `overwrite_typed`：每个光标替换后面 N 个字符（不过行尾）或选区，光标放到输入的文字后面，保留 id，之后照常触发补全（`on_text_typed`）。
  - 撤销：`EditIntent::Overwrite`，`is_adjacent` 认下一次替换从上一次结尾开始，连续输入合成一次撤销；`collapse_for_intent` 和 DeleteForward 一样放回范围开头。
  - element.rs `layout_cursors`：改写模式且没有选区时光标宽度到下一个字符（行尾为半个行高），画的时候块用 caret 颜色的一半透明度。
  - `editing::ToggleInsertState` 绑在 INPUT 上下文的 Insert；`FileEditor::toggle_insert_state`；keymap 表 `EditorToggleInsertState`。
  - vendor 测试 `test_overwrite_mode_replaces_the_characters_after_each_caret`（多光标、行尾、不补括号、一次撤销、选区、切回插入）。
  - Linux Xvfb 实测：Paste.kt 里 Insert 后光标变成块，打 `bb =(` 替换了 `a = 1` 且没补 `)`，再按 Insert 切回插入。
  - 没做：Settings › Editor › General › Appearance 的 Use block caret、状态栏提示（IntelliJ 也没有）。
