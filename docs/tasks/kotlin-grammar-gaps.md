---
id: kotlin-grammar-gaps
title: "Kotlin 里语法树断开的写法：上下文参数、显式幕后字段"
features: "编辑器：语法；代码导航；补全"
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/kotlin-grammar-gaps
pr:
claimed: 2026-12-25
files: src/index/symbols.rs、src/index/locals.rs、src/index/context_parameters.rs（新）
---

## 要做什么

tree-sitter 的 Kotlin 语法不认识较新的写法（IntelliJ 源码 8145 个 Kotlin 文件里 712 个有）：

- `context(session: Session)` 写在函数、属性前：`session` 不算参数，跳转、改名、补全都没有；和 `fun` 同一行时整个函数从索引里丢掉。
- 类型里的 `context(S) () -> Unit`：外面的函数在索引里变成一个叫 `context` 的扩展函数。
- `val state: StateFlow<Int>` 下一行 `field = MutableStateFlow(0)`：多出一个叫 `field` 的假属性。

办法和 Java 的 `blank_unread` 一样：解析前换成空格；上下文参数再单独当成参数处理。

## 进度

### 2026-12-25

- 认领。
