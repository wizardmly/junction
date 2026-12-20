---
id: kotlin-smart-cast
title: Kotlin smart cast 后按转换后的类型解析成员
features: [代码索引与跳转, 代码补全]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/kotlin-smart-cast
pr:
claimed: 2026-12-20
files: [src/index/nav.rs, src/infra/index_code_model.rs, src/index/import_function.rs]
---

## 要做什么

Kotlin 的 smart cast（`when (state) { is Success -> state.feed }`、`if (x is Foo) { x.bar() }`）之后，Junction 仍按变量声明的类型（`NewsFeedUiState`）找成员：补全列不出 `feed`，Ctrl+B / Quick Documentation 靠按名字兜底。Compose 的 UiState 写法里很常见。

## 进度

### 2026-12-20

- 认领。
