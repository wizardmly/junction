---
id: move-copy-existing-file
title: 移动 / 复制撞到同名文件时问 Overwrite / Skip
features: [M1]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/move-copy-existing-file
pr:
claimed: 2026-12-30
files: [src/ui/file_conflicts.rs, src/ui/file_menus.rs, src/ui/workspace/files.rs]
---

## 要做什么

Project 窗口里剪切 / 复制粘贴、拖放、F5 / F6 到已有同名文件的目录时，现在什么都不做、也不提示。IntelliJ 弹 “File 'x' already exists in directory …”（Overwrite / Skip / 全部覆盖 / 全部跳过），同名目录合并。

- 同目录复制出来的名字保留扩展名（`Foo_copy.kt`，现在是 `Foo.kt_copy`）。

## 进度
