---
id: kotlin-grammar-gaps
title: "Kotlin 里语法树断开的写法：上下文参数、显式幕后字段"
features: "编辑器：语法；代码导航；补全"
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/kotlin-grammar-gaps
pr: 767
claimed: 2026-12-25
files: src/index/symbols.rs、src/index/locals.rs、src/index/kotlin_types.rs、src/index/context_parameters.rs（新）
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
- `src/index/context_parameters.rs`（新）：`unread` 找出声明前的 `context(…)`、函数类型里的 `context(S)`、显式幕后字段的 `field` / `field: T`，`symbols::readable` 解析前换成空格（`field = x` 于是读成属性的初始值；setter 里的 `field = value` 不动）。`declared` 再从文字里读出上下文参数和它们所在的声明；`_` 不算。
- `locals::resolve` / `visible_in` 把上下文参数当成参数（更近的同名声明会遮住它）；`kotlin_types::declaration` 认得它的类型，`session.` 能列出成员。有显式幕后字段的属性，在文件里按字段的类型算（`backing_field`）。
- 顺带修：`locals::is_member_access` 以前对所有语言都把 `->` 当成成员访问，箭头后第一个名字（`one -> one.g()`）不算用处，改名会漏；现在只对 C / C++ / Objective-C。`is_bare_parameter`：Java `x -> …`、JavaScript `x => …`、Kotlin `fun(x) { … }` 只有一个名字的参数以前不算声明。
- 核对：`kotlin_syntax` 说没错、tree-sitter 有 ERROR 的文件，IntelliJ 的 8145 个里 712 → 38，另一份 1453 个是 0；4.3 万处跳转、两套补全结果不变。索引缓存版本加一。Linux 窗口里试过跳转、改名、补全、Structure。

没做（只在那一处有错）：

- `when` 里的 `else if x ->`、`!is A if x ->` 守卫，按名字解构 `(val a, val b) = …`，`fun(a, b) { … }` 的第二个起不写类型的参数。
- `val a = b` 下一行以 `(x as T).c = …` 开头，语法树当成对 `b` 的调用。
