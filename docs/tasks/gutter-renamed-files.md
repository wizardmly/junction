---
id: gutter-renamed-files
title: 改名 / 移动后的文件，gutter 只标改过的行
features: [M3]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/gutter-renamed-files
pr: 871
claimed: 2026-12-29
files: [src/git/ops.rs, src/ui/file_editor.rs]
---

## 要做什么

Rename、Move 重构用 `git mv` 移动文件后，编辑器 gutter 把整个文件标成新增（绿色），因为按新路径去读 HEAD 读不到。照 IntelliJ：和原路径的 HEAD 版本比较，只标改过的行。

## 进度

- 2026-12-29：做完。`git::ops::head_text`：HEAD 没有这个路径时，用 `diff --cached --find-renames` 找原路径；编辑器打开和 `sync_with_disk` 都用它。`sync_with_disk` 的 unversioned 判断改成和打开时一样（以前已暂存的新文件会被当成未纳入版本控制）。虚拟屏实测移动 `NavActivity.kt` 只标 package 和新 import 两行。
