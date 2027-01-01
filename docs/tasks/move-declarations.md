---
id: move-declarations
title: 编辑器里 F6：把 Kotlin 顶层声明移到别的文件 / 包
features: 重构 › Move
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/move-declarations
pr:
claimed: 2027-01-01
files: src/index/move_declarations.rs, src/index/move_refactoring.rs, src/usecase/rename_symbol.rs, src/ui/move_declarations_dialog.rs, src/ui/file_editor/, src/ui/workspace/
---

## 要做什么

Android Studio 在 Kotlin 编辑器里按 F6（Refactor › Move）打开 “Move” 对话框：Package、File name，和文件里
顶层声明的勾选列表（光标所在的默认勾上）。确定后把声明（连注释、注解）移到目标文件，补 / 删 import，更新别处的引用，
private 可见性冲突弹 “Problems Detected”。对照 `K2MoveModel` / `K2MoveDialog`。现在 Junction 只能移动整个文件。

## 进度
