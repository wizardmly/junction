---
id: kotlin-extension-completion
title: Kotlin 补全列出适用于接收者的扩展函数和扩展属性
features: [代码补全]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/kotlin-extension-completion
pr:
claimed: 2026-12-23
files: [src/index/symbols.rs, src/index/store.rs, src/index/libraries.rs, src/index/extensions.rs, src/infra/index_code_model.rs, src/usecase/complete_code.rs, src/domain/completion.rs]
---

## 要做什么

- `topics.` 后面没有 `map` / `filter`，`Modifier.` 后面没有 `padding`，工程自己写的 `fun Topic.toEntity()` 也不列：补全现在只有类型自己的成员和固定的 `let` / `also` 等。
- 照 K2 的 `K2CallableCompletionContributor`：适用于接收者类型（含父类型、类型实参、泛型上界）的扩展都列出，排在成员后面；没 import 的排在最后，选中时补 import。
- 索引里要记下扩展的接收者。

## 进度

### 2026-12-23

- 认领。
