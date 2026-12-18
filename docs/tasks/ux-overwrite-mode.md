---
id: ux-overwrite-mode
title: Insert 键切换改写模式（Toggle Insert/Overwrite），块状光标
features: [M9]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-overwrite-mode
pr:
claimed: 2026-12-18
files: [vendor/gpui-base/src/input/base/state.rs, vendor/gpui-base/src/input/base/element.rs, src/ui/file_editor/editing.rs, src/ui/file_editor.rs, src/ui/keymap.rs]
---

## 要做什么

IntelliJ 的 `EditorToggleInsertState`（Toggle Insert/Overwrite，$default 键 Insert）：`ToggleInsertStateAction` 切换编辑器的 `isInsertMode`（每个编辑器各自记）。改写模式下打字走 `EditorModificationUtilEx.insertStringAtCaret(…, toProcessOverwriteMode = true)`：有选区先删选区，否则用输入的字符替换光标后同样多的字符，不越过行尾；`TypedHandler` 在改写模式下直接 `typeChar`，不做括号 / 引号配对等智能输入；粘贴不受影响。光标画成块状（`isInsertMode != isBlockCursor`）。Junction 现在 Insert 键什么都不做。

## 进度
