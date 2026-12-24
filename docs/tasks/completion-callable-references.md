---
id: completion-callable-references
title: "`::` 后面的补全（`viewModel::refresh`、`Foo::class.java`）"
features: 编辑器 › 代码补全
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/completion-callable-references
pr:
claimed: 2026-12-24
files: src/usecase/complete_code.rs, src/domain/completion.rs, src/infra/index_code_model.rs, src/ui/completion.rs, src/index/nav.rs
---

## 要做什么

- Kotlin / Java 的 `x::name` 选中函数后多插入了 `()`，IntelliJ 只插入名字。
- Kotlin 的 `Foo::` 后面没有 `class`、`class.java`，也没有伴生对象的成员；函数类型参数的函数列了两次。
- `::name`（没有接收者）里列出了局部变量、参数和关键字，这些都不能引用。
- 输入 `::` 时 Kotlin 自动弹出（IntelliJ 的 `autoPopupColon`）。
- Java 的 `Foo::` 没有静态方法和 `new`，却列出了字段。

## 进度

### 2026-12-24

- 认领。
