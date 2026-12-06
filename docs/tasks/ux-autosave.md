---
id: ux-autosave
title: 像 Android Studio 一样自动保存
features: [自动保存]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-autosave
pr: 388
claimed: 2026-12-06
files: [src/ui/file_editor/documents.rs, src/ui/file_editor.rs, src/ui/run_service.rs, src/ui/test_service.rs, src/ui/commit_view.rs, src/ui/workspace/vcs.rs, src/ui/workspace/mod.rs]
---

## 要做什么

复刻体验走查发现：Junction 只有 Ctrl+S、关标签和个别重构前才把编辑器内容写盘。Android Studio 没有“未保存”的概念：切到别的应用、构建 / 运行 / 测试、提交、退出前都会 `FileDocumentManager.saveAllDocuments()`。结果是在 Junction 里改了代码直接 Run，构建的是旧代码；Commit 窗口看不到刚改的文件。

## 进度

- 2026-12-06：新模块 `ui/file_editor/documents.rs`：全局 `OpenDocuments`（`WeakEntity<FileEditor>` 列表，`FileEditor::new` 里 `register`），`save_all_documents_now(cx)` 逐个 `save_now`（只写有改动的，见 `save_now` 里和 `saved` 的比较），`save_all_documents(cx)` 用 `cx.defer` 等当前 update 结束再存（从编辑器自己的 gutter 点运行时不会重复借用）。调用点：`RunService::start_build`（Make、生成签名包、Run 前的构建）和 `launch`、`TestService::start`（用 defer 版）；`CommitView::do_commit`、`Workspace::on_commit`（Ctrl+K）、`on_app_quit`、`on_window_should_close`、`observe_window_activation` 失去焦点时（用立即版）。
- 实测（nowinandroid）：改 MainActivity.kt 不按 Ctrl+S，`git status` 干净；Ctrl+K 后出现 ` M MainActivity.kt`。再改一处，开一个 xterm 并把焦点给它，文件立刻写盘。
- 没做：Settings › Appearance & Behavior › System Settings › Autosave 的两个选项（按 AS 默认：切换应用时保存开、空闲 15 秒保存关）；切到内置 Terminal 时保存。
