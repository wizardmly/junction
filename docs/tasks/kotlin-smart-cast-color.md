---
id: kotlin-smart-cast-color
title: "Kotlin 智能转换的背景色"
features: 编辑器
status: done
owner: "Claude（项目线程）/ 替 Megan 干活"
branch: task/kotlin-smart-cast-color
pr: 808
claimed: 2026-12-26
files: [src/index/kotlin_smart_casts.rs, src/index/kotlin_reference_colors.rs, src/index/smart_cast.rs, src/theme.rs, vendor/gpui-component/src/highlighter/registry.rs]
---

## 要做什么

IntelliJ 在被智能转换的变量下面画浅绿背景（`KotlinHighlightInfoTypeSemanticNames.SMART_CAST_VALUE`，深色 `#1A3B2D`，浅色 `#DBFFDB`；隐式接收者是 `SMART_CAST_RECEIVER`），悬停提示 “Smart cast to Foo”。

- 只在用到的地方确实需要转换后的类型时画（`x is String` 之后的 `x.length` 画，`println(x)` 不画）。
- 在 docs/tasks/kotlin-reference-colors.md 的后台计算里一起算，用 `nav::smart_cast` / `smart_cast::at` 认出的转换。
- 宁可漏画也不要画错；和编译器核对（K2 的 `KaSmartCastedReceiver` / `smartCastInfo`）。

## 进度

- 2026-12-26：做了成员访问的接收者。
  - `index::kotlin_smart_casts::smart_casts`：遍历语法树里的 `navigation_expression`，先用 `smart_cast::told`（只看检查，不解析声明）筛出检查过的值，再用 `kotlin_types::smart_cast_at` 取声明类型和转换后类型，同一函数 / lambda 里同一个值只问一次。结果接在 `kotlin_reference_colors::colors` 后面。
  - 画的条件：可空值用了 `.`，或转换后的类才有这个成员。索引里扩展的接收者不记 `?`，可空接收者的扩展靠声明行里的 `?.name` 认。
  - 颜色名 `variable.smartcast` 要在 vendor 的 `ThemeStyle` 里登记，否则静默不画。
  - 一开始直接对每个访问跑 `smart_cast::at`，45 KB、1200 处高亮要 50 秒（`locals::resolve` 每次遍历整棵树）；现在 32 KB、600 处约 2 秒，一般文件几十处。
  - 没做：实参 / 赋值 / `return` 按期望类型判断、隐式接收者、悬停提示。
