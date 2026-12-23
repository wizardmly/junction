---
id: kotlin-branch-types
title: Kotlin 的 if / when / try 表达式也能推出类型
features: [编辑器, Type Info, 补全, Introduce Variable]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/kotlin-branch-types
pr:
claimed: 2026-12-23
files: [src/index/kotlin_types.rs, src/index/branches.rs, src/index/kotlin_signature.rs, src/index/type_info.rs]
---

## 要做什么

- `val state = when (result) { … }`、`if (a) b else c`、`try { … } catch …` 现在推不出类型：后面 `state.` 的补全和跳转、Type Info、Introduce Variable / Extract Function 写的类型都没有。
- 照 Kotlin：各分支最后一个表达式的类型取共同的父类型，`return` / `throw` / `error()` 的分支不算，`null` 的分支让结果可空。
- lambda 以这样的表达式结尾时（`map { if (x) a else b }`）同样。

## 进度

### 2026-12-23

- 认领。
