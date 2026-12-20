---
id: property-getter-to-initializer
title: Kotlin 意图 Convert property getter to initializer
features: [意图（Alt+Enter）]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/property-getter-to-initializer
pr: 697
claimed: 2026-12-20
files: [src/index/intentions.rs, src/domain/intentions.rs]
---

## 要做什么

上一轮（#696）做了 Convert property initializer to getter，反方向的 Convert property getter to initializer 还没有。照 IntelliJ 的 `ConvertPropertyGetterToInitializerIntention`（plugins/kotlin/code-insight/intentions-k2）和 `ConvertPropertyGetterToInitializerUtil.kt` 做，测试数据在 plugins/kotlin/idea/tests/testData/intentions/convertPropertyGetterToInitializer。

## 进度

### 2026-12-20

- 认领。
- 做完。`index::intentions::getter_to_initializer(root, text, caret)`，放在 `intentions()` 里（不需要类型信息，走普通 `Choice::Intention`）。光标往上找 `getter` 节点（`stopSearchAt = false`，getter 里任意处都行）；属性是 getter 的父节点，或者往前跳过 getter / setter 兄弟节点找到的 property_declaration（tree-sitter-kotlin 把下一行的访问器做成属性的兄弟节点，同一行的才是子节点）。
- 判断照 `canConvertToInitializer`：属性里没有 `=` / property_delegate / receiver_type，getter 没有 modifiers（注解），属性和所在类都没有 `expect`，所在类不是 interface（companion object 不算）；`singleExpressionBody`：`= 表达式`，或代码块里只有一句 `return 表达式`（`return@label` 不算）。
- 改写：从 variable_declaration 末尾到 getter 末尾替换成 ` = 表达式`；getter 前有 setter 时保留它（IntelliJ 先设初始化式再删 setter 之后到 getter 的部分）。光标到属性末尾（有 setter 时是 setter 末尾，同 `updater.moveCaretTo(property.endOffset)`）。
- 和 IntelliJ 不同：属性和 getter 之间有注释时不提供（hasComment / hasComment2 的结果是 `val p: Int // comment\n        = 1`，不值得照抄）。
- 顺带修 #696 的 `property_initializer_to_getter`：下一行的 getter / setter 是兄弟节点，原来只看子节点，`var a: Int = 0` + 下一行 `get() = 1` 会误出现；加了 `following_accessors`。
- 单测 `converts_a_property_getter_to_an_initializer`（simple、block、run、setterBeforeGetter、hasComment3、inCompanionOfInterface、multiStatementBlock、annotatedGetter、hasInitializer、inInterface、extentionProperty、expect）；Linux Xvfb 实测（nowinandroid）。
