---
id: ux-read-only-typing-hint
title: 在只读文件里打字时提示 “File is read-only”
features: docs/FEATURES.md 第 49 节
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-read-only-typing-hint
pr: 506
claimed: 2026-12-11
files: vendor/gpui-base/src/input/base/state.rs, vendor/gpui-base/src/input/editor/indent.rs, src/ui/file_editor.rs, src/ui/file_editor/editing.rs, src/ui/logcat_view/mod.rs, docs/FEATURES.md
---

## 要做什么

在库源码（JDK、依赖的源码）或某个版本的文件里打字、按 Enter / Backspace / Delete / Tab、粘贴，或用 Duplicate Line、Delete Line、Comment 这类编辑动作时，Junction 什么都不做也不说，看起来像键盘失灵。IntelliJ 在这时弹出 “File is read-only” 提示（`EditorModificationUtil.requestWriting` → `FileDocumentManager.WriteAccessStatus.NON_WRITABLE`，文案是 CoreBundle 的 `editing.read.only.file.hint`）。照着加上。

## 进度

- 2026-12-11：vendor `InputEvent::ReadOnlyEdit`，输入框是 readonly（不是 disabled）时拒绝用户编辑就发出（`reject_readonly_edit`，在 `replace_text_in_range`、`replace_and_mark_text_in_range`、`replace_text_in_ranges`、`delete_selections`、`paste`、`apply_indent` 里调用；Tab 照旧往上传）。`FileEditor::read_only_hint` 收到它、或 `edit_with` / `edit_carets` / `delete_line` 碰到只读时推一个 `id::<ReadOnlyHint>` 的通知 “File is read-only”。vendor 测试 `test_readonly_rejects_user_edits_only` 加了事件计数（程序改动、disabled 不发）。Xvfb：Open Repository Version 打开的文件里打 3 个字只弹一个提示，Ctrl+D 也弹，方向键、Ctrl+A、Ctrl+C、点击不弹。
