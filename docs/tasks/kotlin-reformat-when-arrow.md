---
id: kotlin-reformat-when-arrow
title: Kotlin 格式化：when 分支箭头单独成行、中缀调用和 as 续行
features: §33
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/kotlin-reformat-when-arrow
pr:
claimed: 2026-12-27
files: src/domain/reformat.rs
---

## 要做什么

用 nowinandroid 的全部 Kotlin 文件跑一遍 Reformat Code，修掉和 IntelliJ 缩进规则不一致的地方：

- `when` 分支的 `->` 单独成行时，箭头后的内容按分支缩进，不按箭头所在行缩进。
- 行尾是中缀调用（`then`、`to` 等）或 `as` / `is` 时，下一行按二元表达式续行。
- 行首是 `as` / `as?` 时要有续行缩进。

## 进度
