---
id: unversioned-git-menus
title: 不在版本控制里的项目不再列出 Git 动作
features: [M7]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/unversioned-git-menus
pr: 859
claimed: 2026-12-29
files: src/ui/file_editor.rs, src/ui/workspace/vcs.rs, src/ui/workspace/search.rs, src/ui/workspace/menu.rs, src/ui/keymap.rs, docs/FEATURES.md
---

## 要做什么

打开不是 git 仓库的项目时，编辑器右键菜单仍有整套 Git 子菜单（Show History、Annotate、Show Diff…），Find Action 也列出 Commit、Push 等，点了没有反应或报错。IntelliJ 对不在版本控制里的文件不显示 Git 组；主菜单和项目树这里已经照做了，补上这两处。

## 进度

- 2026-12-29：`file_editor.rs` 右键菜单按 `repository.is_versioned()` 且不是库文件决定有没有 Git 子菜单；`Workspace::vcs_operations`（VCS 弹窗和 Find Action 共用）在没有版本控制时只给 Create Git Repository；`menu::find_action_entries` 把 `keymap::GIT` 组的动作置灰（VCS 弹窗除外）。
- Linux Xvfb 实测（Jetchat，不在 git 里）：右键菜单、Find Action 搜 commit 只剩 Commit 工具窗口；版本控制下拉、Git 窗口、本地历史正常。
- 另见：本地历史和独立 Diff 窗口按 Esc 不关（下一个任务）。
