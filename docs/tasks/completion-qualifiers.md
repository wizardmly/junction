---
id: completion-qualifiers
title: `Foo::class.`、import 别名和同名类后面的成员补全
features: [M7]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/completion-qualifiers
pr:
claimed: 2026-12-30
files: [src/index/, src/infra/index_code_model.rs, src/usecase/complete_code.rs]
---

## 要做什么

在 nowinandroid 上逐个 `a.b` 处查补全时发现的三个缺口：

1. `Foo::class.` 什么都不列（应列 `java`、`simpleName` 等）。
2. `import a.Bar as Baz` 后 `Baz.` 什么都不列。
3. `Modifier.` 混进同名的 JDK `java.lang.reflect.Modifier` 的静态成员。

## 进度
