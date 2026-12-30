---
id: move-name-clash
title: 移动代码到已有同名声明的包时提示冲突
features: [M7]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/move-name-clash
pr:
claimed: 2026-12-30
files: [src/index/move_clashes.rs, src/ui/workspace/files.rs, src/ui/file_menus.rs]
---

## 要做什么

F6 / 拖放 / 剪切粘贴把 `.kt` / `.java` 移到另一个包时，目标包里已经有同名的类（或同签名的顶层函数、属性）会直接移过去，编译就坏了。IntelliJ 先弹 Conflicts（`checkNameClashConflicts`）。

## 进度
