---
id: kotlin-null-smart-cast
title: Kotlin 判空之后的变量按非空算（智能转换），Type Info 显示 smart cast from
features: [编辑器, Type Info, Extract Method]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/kotlin-null-smart-cast
pr:
claimed: 2026-12-23
files: [src/index/smart_cast.rs, src/index/kotlin_types.rs, src/index/type_info.rs, src/ui/file_editor/type_info.rs]
---

## 要做什么

- `if (user != null) { … }`、`user ?: return`、`if (user == null) return` 之后，`index::kotlin_types` 仍把 `user` 当 `User?`：Extract Function 的参数写成 `User?`，后缀模板多列 `nn` / `null`、少列 `if` / `for`，Introduce Variable 写出的类型多一个 `?`。
- 按 Kotlin 的数据流规则算：条件（`&&` / `||` / `!`、`== null`、`is`、`isNullOrEmpty()`）、`when` 分支、提前退出、`!!`、`as T`、`requireNotNull` 等；只对稳定的值（`val`、参数、没被重新赋值的局部 `var`、同包里没有 getter / 委托 / open 的 `val` 属性）。
- Type Info 照 `KotlinHighLevelExpressionTypeProvider` 显示第二行 `smart cast from …`。

## 进度

### 2026-12-23

- 认领。
