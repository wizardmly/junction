---
id: ux-read-only-typing-hint
title: 在只读文件里打字时提示 “File is read-only”
features: docs/FEATURES.md 第 49 节
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-read-only-typing-hint
pr:
claimed: 2026-12-11
files: vendor/gpui-base/src/input/base/state.rs, vendor/gpui-base/src/input/editor/indent.rs, src/ui/file_editor.rs, src/ui/file_editor/editing.rs, src/ui/logcat_view/mod.rs, docs/FEATURES.md
---

## 要做什么

在库源码（JDK、依赖的源码）或某个版本的文件里打字、按 Enter / Backspace / Delete / Tab、粘贴，或用 Duplicate Line、Delete Line、Comment 这类编辑动作时，Junction 什么都不做也不说，看起来像键盘失灵。IntelliJ 在这时弹出 “File is read-only” 提示（`EditorModificationUtil.requestWriting` → `FileDocumentManager.WriteAccessStatus.NON_WRITABLE`，文案是 CoreBundle 的 `editing.read.only.file.hint`）。照着加上。

## 进度
