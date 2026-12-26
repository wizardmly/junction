---
id: ux-find-bar
title: 编辑器 Find / Replace 栏照 IntelliJ 补齐（查询跨文件保留、历史、多行、In Selection、Preserve Case）
features: 第 12 节
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-find-bar
pr: 776
claimed: 2026-12-26
files: src/ui/find_bar.rs, src/ui/file_editor.rs, src/domain/preserve_case.rs, src/domain/mod.rs
---

## 要做什么

对照 IntelliJ 的 `EditorSearchSession` / `SearchTextArea` / `PreserveCaseUtil` / `FindUtil`：查找词和选项所有编辑器共享；查找、替换历史（Alt+↓）；Ctrl+Shift+Enter 换行做多行查找；多行选区上 Ctrl+R 只在选区里替换（In Selection，Ctrl+Alt+E）；Preserve Case。

## 进度

- 2026-12-26：做完。`find_bar.rs`：全局 `FindState`（词、选项、历史）、两个框换成 `TextareaState`（`submit_on_enter`，最多长到 5 行）、`step_from_closed`（栏关着时 F3）、`in_selection`。`domain/preserve_case.rs` 照 `replaceWithCaseRespect`。剩下：历史持久化、查找栏的 In Comments / Strings 过滤。
