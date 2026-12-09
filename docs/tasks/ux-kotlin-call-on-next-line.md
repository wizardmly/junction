---
id: ux-kotlin-call-on-next-line
title: 体验：Kotlin `when` 分支以 `(` 开头时不再误报语法错误
features: "语法错误检查"
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-kotlin-call-on-next-line
pr: 454
claimed: 2026-12-09
files:
  - src/index/symbols.rs
---

## 要做什么

```kotlin
return when {
    (this.width <= 300.dp) -> PostLayout.VERTICAL
    (this.width <= 700.dp) -> PostLayout.HORIZONTAL_SMALL
```

Kotlin 从不把下一行的 `(` 接成上一行的调用，但 tree-sitter-kotlin-sg 把 `PostLayout.VERTICAL⏎(this.width <= 700.dp)` 读成调用，第二个分支的 `->` 前面没了条件，报语法错误（compose-samples JetNews `glance/ui/Post.kt:57`）。

## 进度
