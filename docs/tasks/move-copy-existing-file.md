---
id: move-copy-existing-file
title: 移动 / 复制撞到同名文件时问 Overwrite / Skip
features: [M1]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/move-copy-existing-file
pr: 879
claimed: 2026-12-30
files: [src/ui/file_conflicts.rs, src/ui/file_menus.rs, src/ui/workspace/files.rs]
---

## 要做什么

Project 窗口里剪切 / 复制粘贴、拖放、F5 / F6 到已有同名文件的目录时，现在什么都不做、也不提示。IntelliJ 弹 “File 'x' already exists in directory …”（Overwrite / Skip / 全部覆盖 / 全部跳过），同名目录合并。

- 同目录复制出来的名字保留扩展名（`Foo_copy.kt`，现在是 `Foo.kt_copy`）。

## 进度

- 2026-12-30：做完。`src/ui/file_conflicts.rs`：`plan` 把来源展开成一个个 `Transfer`（同名目录合并），`resolve` 对每个重名文件弹窗，`copy_name` 给同目录副本起名；`file_menus.rs` 的 `transfer_to` 先保存编辑器、计划、询问，`carry_out` 执行。覆盖前内容记 Local History（“Before overwriting”），`retarget_tabs` 关掉被覆盖文件的标签。Linux Xvfb 测过剪切覆盖、复制副本名、Esc 跳过、回车覆盖；目录合并是单测。
  剩下：合并带代码的目录时（走 `MoveCode`）空的源目录不删。
