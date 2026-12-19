---
id: surround-with-context
title: Surround With 照 IntelliJ 只在代码块里列语句包裹，补上折叠注释包裹
features: 编辑器 / Surround With
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/surround-with-context
pr:
claimed: 2026-12-19
files:
  - src/domain/surround.rs
  - src/index/surround.rs
  - src/ui/file_editor/fixes.rs
---

## 要做什么

在 nowinandroid 的 ForYouViewModel.kt 里选中几个属性声明按 Ctrl+Alt+T，弹窗列出 if / try / while 等语句包裹，
包上就是错的代码。IntelliJ 的 Kotlin / Java 语句包裹只对代码块里的语句（`findStatements` / `findStatementsInRange`），
类成员、文件顶层的声明上不列；任何整行都能用的是 `CustomFoldingSurroundDescriptor` 的
“<editor-fold...> Comments” 和 “region...endregion Comments”，Junction 还没有。

## 进度

### 2026-12-19

- 认领。
