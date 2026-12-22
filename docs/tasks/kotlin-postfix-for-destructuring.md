---
id: kotlin-postfix-for-destructuring
title: Kotlin 后缀补全的 for destructuring（`map.for` → `for ((key, value) in map)`）
features: [Live Templates]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/kotlin-postfix-for-destructuring
pr:
claimed: 2026-12-22
files: [src/domain/postfix_templates.rs, src/ui/file_editor/postfix.rs, src/ui/completion.rs, src/index/types.rs]
---

## 要做什么

照 IntelliJ 的 `KotlinForDestructuringPostfixTemplate`：`.for` 用在 Map 上，或者元素是 `Pair` / `Triple` / `IndexedValue` / `Map.Entry` / data class 的集合上时，展开成 `for ((key, value) in map) {}`，每个分量名字是一个模板变量；它在提供者里排在 `for` 前面，所以两个都适用时 Tab 用它，补全弹窗里两个都列出。

## 进度

### 2026-12-22

- 认领。
