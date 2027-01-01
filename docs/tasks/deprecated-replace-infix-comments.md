---
id: deprecated-replace-infix-comments
title: "ReplaceWith：中缀调用、类型别名和保留注释"
features: 编辑器
status: done
owner: "Claude（项目线程）/ 替 Megan 干活"
branch: task/deprecated-replace-infix-comments
pr: 934
claimed: 2027-01-01
files: [src/index/replace_with.rs, src/index/overloads.rs, src/domain/intentions.rs, src/ui/file_editor/fixes.rs]
---

## 要做什么

- 中缀调用和类型别名。
- 保留用处里的注释（IntelliJ 的 `CommentSaver`）。

## 进度

- 2026-12-30：从 [deprecated-replace-forms](deprecated-replace-forms.md) 拆出。
- 2027-01-01：完成。
  - 中缀调用：`Use::infix`、`Fill::infix`（新函数是 `infix` 时保持 `a new b`）；`overloads::infix` 认中缀名两侧的 `/* … */`。
  - 类型别名：`typealias A = Old` 本来就走类型用处的路径，加了测试。
  - 注释：`Comments`（跟实参走）、`lost_comments`（没处放的放到结果前面，`//` 单独成行，放不下就不提供修复）。没有照搬 IntelliJ `CommentSaver` 的排版。
  - 顺带修了两处：Alt+Enter 里 ReplaceWith 排在意图前面；参数列表里有 `//` 时 “合成一行” 会把代码注释掉，现在不提供。
