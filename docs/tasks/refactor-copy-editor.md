---
id: refactor-copy-editor
title: 编辑器里 F5：Refactor › Copy
features: 重构 › Copy
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/refactor-copy-editor
pr: 928
claimed: 2027-01-01
files: src/ui/file_editor.rs, src/ui/file_editor/refactor_this.rs, src/ui/file_menus.rs, src/ui/workspace/, src/ui/keymap.rs, src/settings.rs
---

## 要做什么

Android Studio 在编辑器里按 F5（Refactor › Copy…，action `CopyElement`）复制当前类 / 文件；现在 Junction 只有项目视图里
能用。编辑器、Refactor 菜单、右键菜单和 Refactor This 都补上，复制对话框加 IntelliJ 的 “Open copy in editor”
（默认勾上，记住）。

## 进度

- 2027-01-01：做完。`file_editor::CopyElement`（F5）发 `FileEditorEvent::Copy`，工作区调用已有的 `file_menus::move_or_copy`；
  对话框加了 “Open copy in editor”（`diff.open_copy_in_editor`），复制成功后发 `FileAction::OpenFile`。Xvfb 实测复制
  一个 Kotlin 文件：新文件打开、弹 Add File to Git。只测了 Linux。
