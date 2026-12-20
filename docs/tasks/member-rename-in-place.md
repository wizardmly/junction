---
id: member-rename-in-place
title: Shift+F6 改成员名时在编辑器里直接改（用处都在本文件的）
features: [在编辑器里改名]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/member-rename-in-place
pr:
claimed: 2026-12-20
files: [src/ui/workspace/files.rs, src/ui/file_editor/rename_in_place.rs]
---

## 要做什么

#693 让局部变量、参数的 Shift+F6 在编辑器里直接改名（`VariableInplaceRenamer`）。AS 对成员也是在编辑器里改（`MemberInplaceRenamer`），Junction 还是弹对话框。这次先做用处都在本文件的成员（private 属性、函数最常见），在别的文件也有用处的成员留给下一个任务。

## 进度

### 2026-12-20

- 认领。
