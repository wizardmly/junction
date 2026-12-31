---
id: file-cache-conflict-diff
title: File Cache Conflict 弹框补 Show Difference
features: [M1]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/file-cache-conflict-diff
pr:
claimed: 2026-12-31
files: [src/ui/file_editor/disk_conflict.rs]
---

## 要做什么

IntelliJ 的 `ConflictResolverDialog` 除了 Load File System Changes / Keep Memory Changes，还有 Show Difference：打开左右对比（File system content / Memory content），里面有 Save Memory Content（等于保留内存内容并关掉两个框）和 Cancel（回到冲突框）。我们缺这个按钮。

## 进度
