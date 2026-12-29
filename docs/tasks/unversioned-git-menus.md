---
id: unversioned-git-menus
title: 不在版本控制里的项目不再列出 Git 动作
features: [M7]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/unversioned-git-menus
pr:
claimed: 2026-12-29
files: src/ui/file_editor.rs, src/ui/workspace/vcs.rs, src/ui/workspace/search.rs, docs/FEATURES.md
---

## 要做什么

打开不是 git 仓库的项目时，编辑器右键菜单仍有整套 Git 子菜单（Show History、Annotate、Show Diff…），Find Action 也列出 Commit、Push 等，点了没有反应或报错。IntelliJ 对不在版本控制里的文件不显示 Git 组；主菜单和项目树这里已经照做了，补上这两处。

## 进度
