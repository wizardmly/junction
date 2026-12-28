---
id: deprecated-replace-all
title: "ReplaceWith：整个项目替换"
features: 编辑器
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/deprecated-replace-all
pr: 845
claimed: 2026-12-28
files: [src/index/replace_with.rs, src/ui/file_editor/fixes.rs, src/ui/workspace/files.rs]
---

## 要做什么

- `ReplaceWith`：整个项目里替换（“Replace usages of 'x' in whole project”）；实参会算两次时照 IntelliJ 先引入局部变量；`a?.old()` 配 `new(this)` 写成 `a?.let { new(it) }`；中缀调用和类型别名；保留用处里的注释。

## 进度

2026-12-28：完成整个项目替换。`replace_with::replace_everywhere` 对 `git grep` 出的 Kotlin 文件里每个整词调 `replace_with`，只留指向同一声明（`Replace::declared`）的；`Workspace::replace_everywhere` 走 `rename_with` 的 `Also::edits` 落盘，撤销复用重命名的 `RenamedInPlace`。顺手修了光标在 `import` 行上也给 “Replace with” 的问题（会把 import 行改坏）。其余几种写法（引入局部变量、`?.let`、中缀和类型别名、保留注释）拆到 [deprecated-replace-forms](deprecated-replace-forms.md)。
