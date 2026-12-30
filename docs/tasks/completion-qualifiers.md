---
id: completion-qualifiers
title: `Foo::class.`、import 别名和同名类后面的成员补全
features: [M7]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/completion-qualifiers
pr: 883
claimed: 2026-12-30
files: [src/index/, src/infra/index_code_model.rs, src/usecase/complete_code.rs]
---

## 要做什么

在 nowinandroid 上逐个 `a.b` 处查补全时发现的三个缺口：

1. `Foo::class.` 什么都不列（应列 `java`、`simpleName` 等）。
2. `import a.Bar as Baz` 后 `Baz.` 什么都不列。
3. `Modifier.` 混进同名的 JDK `java.lang.reflect.Modifier` 的静态成员。
4. （带上 Compose 源码扫时发现）`Modifier.` 列不出任何扩展函数。

## 进度

2026-12-30：

- `kotlin_signature::Tail::ClassLiteral`，`kotlin_types` 里 `X::class` 的类型是 `KClass<X>`。
- `nav::unaliased` 把别名换回原名（接收者和 `type_qualified`）。
- `of_scope` 对 Kotlin 也生效（不含 `java.lang` 那一档），`extensions::object_types_where` 同样过滤。
- `object_types` 找 `companion object` 时跳过注释行。
- 查法：把库的 sources jar 解开当 `Library` 建索引，对工程里每个 `a.b` 先 `nav::definitions`，只有一个目标时看补全里有没有 `b`。不带库扫出来的大多是假缺口。
- 剩下的缺口：`R.` / `R.string.` 等资源引用完全没有补全（另开任务 completion-resources）。
