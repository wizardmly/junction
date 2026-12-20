---
id: kotlin-smart-cast
title: Kotlin smart cast 后按转换后的类型解析成员
features: [代码索引与跳转, 代码补全]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/kotlin-smart-cast
pr: 709
claimed: 2026-12-20
files: [src/index/nav.rs, src/infra/index_code_model.rs, src/index/import_function.rs]
---

## 要做什么

Kotlin 的 smart cast（`when (state) { is Success -> state.feed }`、`if (x is Foo) { x.bar() }`）之后，Junction 仍按变量声明的类型（`NewsFeedUiState`）找成员：补全列不出 `feed`，Ctrl+B / Quick Documentation 靠按名字兜底。Compose 的 UiState 写法里很常见。

## 进度

### 2026-12-20

- 认领。
- 做完。`nav::smart_cast(text, at, name)`：按文本从光标往外看包住它的分支 / 块：同一行开头的 `is T ->`（找外面的 `when (name)` 或 `when (val name = …)`）、`{` 前面的 `is T ->` / `name is T ->`、`if (… name is T …) {`（没有 `||`），到函数等声明的 `{` 为止。`receiver_type` 在 Kotlin 的非调用名字上先试它，返回写出来的类型（`FeedState.Success`）。
- 带限定的类型：新加 `nav::owned_by(container, ty)` / `nav::names_type(symbol, ty)`，简单名照旧比容器最后一段，`Outer.Inner` 比容器结尾；`with_supers`、Ctrl+B 的排序、`receiver_type` 里找成员的两处、补全的 `IndexCodeModel::members` 都改用它；`import_function` 的接收者类型取简单名（扩展函数的接收者按简单名比）。
- 测试 `a_smart_cast_types_its_branch`（nav）、`a_smart_cast_offers_that_class_members_only`（补全，两个同名 `Success` 类）；Linux Xvfb 实测 nowinandroid NewsFeed.kt。
- 剩下：`if (x !is T) return` 之后、`x as T` 之后、`&&` 右边（`x is T && x.ok`）、`is` 后面写的是简单名时同名类仍会混在一起。
