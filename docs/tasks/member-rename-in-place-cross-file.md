---
id: member-rename-in-place-cross-file
title: Shift+F6 改成员名时在编辑器里直接改（别的文件也有用处的）
features: [在编辑器里改名]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/member-rename-in-place-cross-file
pr:
claimed: 2026-12-20
files: [src/ui/workspace/files.rs, src/ui/file_editor/rename_in_place.rs, src/ui/file_editor/templates.rs, src/index/nav.rs]
---

## 要做什么

接 member-rename-in-place（#698）：在别的文件也有用处的成员（公开属性、函数）照 IntelliJ 的 `MemberInplaceRenamer` 也在编辑器里改：先改本文件，Enter / 完成时再把其他文件的用处改掉；Esc 不动其他文件。

## 进度

### 2026-12-20

- 认领。
