---
id: kotlin-reformat-when-arrow
title: Kotlin 格式化：when 分支箭头单独成行、中缀调用和 as 续行
features: §33
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/kotlin-reformat-when-arrow
pr: 823
claimed: 2026-12-27
files: src/domain/reformat.rs
---

## 要做什么

用 nowinandroid 的全部 Kotlin 文件跑一遍 Reformat Code，修掉和 IntelliJ 缩进规则不一致的地方：

- `when` 分支的 `->` 单独成行时，箭头后的内容按分支缩进，不按箭头所在行缩进。
- 行尾是中缀调用（`then`、`to` 等）或 `as` / `is` 时，下一行按二元表达式续行。
- 行首是 `as` / `as?` 时要有续行缩进。

## 进度

- 2026-12-27：完成。改动都在 `src/domain/reformat.rs`：`reformat_pass` 里的 `arrow`（箭头行后的括号、下一行按分支缩进）、`ends_with_infix`、行首 `as`/`as?`、`Previous::if_indent`（`else` 对齐它的 `if`），`when_entries` 把 `if` 的 `else` 和没带花括号的语句体并进同一个分支。测试数据取自 IntelliJ 的 `WhenEntryExpr.after.kt`。
- 没改的差异（和 IntelliJ 一致，nowinandroid 用的是 ktlint 所以不同）：箭头本身缩一级、`&&` 续两级、命名实参换行后的值缩一级、多行分支之间插空行、超过 120 列换行。
