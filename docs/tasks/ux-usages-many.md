---
id: ux-usages-many
title: 用处高亮：常见参数名也按作用域区分
features: [光标处标识符的用处高亮]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-usages-many
pr: 377
claimed: 2026-12-06
files: [src/ui/file_editor/caret_usages.rs]
---

## 要做什么

ux-usages-semantic 超过 300 处时直接按名字高亮，但常见的参数名正是出现最多的：Signal 的 MessageTable.kt（7600 行）里 `threadId` 出现 410 次，光标在某个函数的参数 `threadId` 上时整个文件都被高亮。

## 进度

- 2026-12-06：在 Signal 的 MessageTable.kt 上计时（release）：按名字找 1ms；`writableDatabase` 143 处逐个用 `SameSymbol` 判断共 13ms，约 0.1ms 一处；参数、局部变量只需解析一次（11ms）。所以 `same_symbol` 先判断参数 / 局部变量（不受处数限制），成员的逐个判断上限从 300 提到 1000（约 100ms，在后台线程）。`threadId` 参数从 410 处降到 2 处。
