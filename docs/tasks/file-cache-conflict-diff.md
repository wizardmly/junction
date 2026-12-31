---
id: file-cache-conflict-diff
title: File Cache Conflict 弹框补 Show Difference
features: [M1]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/file-cache-conflict-diff
pr: 903
claimed: 2026-12-31
files: [src/ui/file_editor/disk_conflict.rs]
---

## 要做什么

IntelliJ 的 `ConflictResolverDialog` 除了 Load File System Changes / Keep Memory Changes，还有 Show Difference：打开左右对比（File system content / Memory content），里面有 Save Memory Content（等于保留内存内容并关掉两个框）和 Cancel（回到冲突框）。我们缺这个按钮。

## 进度

- 2026-12-31：`file_editor/disk_conflict.rs` 加 `show_difference`：在冲突框上叠一个对话框，里面是 `DiffView` 的 `DiffSource::Texts`。Save Memory Content 用 `window.defer` 再关掉下面的冲突框，走和 Keep Memory Changes 一样的 `answer`。
- 剩下：对比框右侧（Memory content）不能编辑；IntelliJ 的自动合并。
- Linux Xvfb 实测：Show Difference → Cancel 回到冲突框；Save Memory Content 关掉两个框并写盘。Windows 未实测。
