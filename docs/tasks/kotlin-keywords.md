---
id: kotlin-keywords
title: 代码补全里的 Kotlin 关键字按位置给
features: 代码补全
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/kotlin-keywords
pr: 779
claimed: 2026-12-26
files: src/index/kotlin_syntax、src/usecase/complete_code.rs、src/infra/index_code_model.rs、src/domain/completion.rs
---

## 要做什么

补全不看位置就给关键字：`return fi` 处给 `final` / `finally`，函数里给 `private`，类体里给 `return`。类体里打 `pr` 回车会插入 `print(...)`。照 IntelliJ 的 `KeywordCompletion` 只给写得进去的。

## 进度

### 2026-12-26

- `kotlin_syntax::keywords`：照 IntelliJ 的做法，把关键字放到光标处，用本项目的 Kotlin 解析器看它是不是被当作那个关键字读、前面有没有语法错误；再按所在位置（类体 / 接口 / object / 函数 / 循环 / 参数表）筛修饰符、`this`、`super`、`return`、`break`。光标前已经闭合的代码块和 import 行不送进解析器。
- `kotlin_syntax::declares` / `CodeContext::declaration`：文件顶层和类体里声明开始处只列关键字（IntelliJ 在这里不列可调用的东西）。`.kts` 不适用。
- 两个词的关键字一次插入：`data class`、`companion object`、`lateinit var`、`const val`、`suspend fun` 等。
- 对过 IntelliJ 的 `completion/testData/keywords`：154 个用例过 123 个。没做的：按文件名建议类名（`class Foo`）、带标签的 `return@x`、按返回类型的 `return emptyList()`、`field`、companion blocks 等需要语言开关的项。
- 耗时（nowinandroid，限定外的补全中位数）11.0ms → 11.7ms。
- 剩下：Java 的关键字还是不看位置给（照 `KeywordCompletionItemProvider` 做）；类体里没有 `override fun` 的补全。
