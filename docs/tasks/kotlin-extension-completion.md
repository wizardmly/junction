---
id: kotlin-extension-completion
title: Kotlin 补全列出适用于接收者的扩展函数和扩展属性
features: [代码补全]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/kotlin-extension-completion
pr: 730
claimed: 2026-12-23
files: [src/index/symbols.rs, src/index/store.rs, src/index/libraries.rs, src/index/extensions.rs, src/index/presentation.rs, src/infra/index_code_model.rs, src/usecase/complete_code.rs, src/domain/completion.rs]
---

## 要做什么

- `topics.` 后面没有 `map` / `filter`，`Modifier.` 后面没有 `padding`，工程自己写的 `fun Topic.toEntity()` 也不列：补全现在只有类型自己的成员和固定的 `let` / `also` 等。
- 照 K2 的 `K2CallableCompletionContributor`：适用于接收者类型（含父类型、类型实参、泛型上界）的扩展都列出，排在成员后面；没 import 的排在最后，选中时补 import。
- 索引里要记下扩展的接收者。

## 进度

### 2026-12-23

- 认领。
- 索引：`Symbol::supers` 给 Kotlin 扩展记 `ext:<类>`（`symbols::EXTENDS`），原有的 `subtypes` 表就能按接收者查；`Symbol::detail` 多了 `on:<接收者>`（不带空格，类型参数写 `*`，有上界的写 `:Comparable`）和 `private` / `internal` / `hidden` / `deprecated` / `local`。两个 `CACHE_VERSION` 升到 14。
- `src/index/extensions.rs`：`value_types` / `object_types`（值和它上面的类型，带类型实参）、`applying`（查表再比类型实参和上界）。标准库类型的上下级写在 `direct_supers` 里，因为内置类型不一定有源码。
- `IndexCodeModel::extensions`：可见性、模块、类里声明的扩展要那个类是 `this`（`implicit_receivers`，会看外层 lambda 的接收者，例如 `RowScope.() -> Unit`）。`completion::overloads`：遮蔽、带 lambda 的多列一项、重载顺序。`kotlin_types::instantiate`：签名代入实际类型。`presentation::short_type`：去掉包名和函数类型里的参数名。
- 顺带：类里声明的扩展不再当成那个类的成员列出；`"text".`、`(a ?: b).` 后也有补全；成员的重载以前只列一个，现在都列。
- 坑：索引格式变了但版本号没变时，旧缓存会让结果看着没生效，调试时换一个 `XDG_CACHE_HOME`。
- 测试：1230 项通过；用 kotlin-stdlib 2.0.21、coroutines 1.9.0 的源码核对 `List` / `Map` / `String` / `Int` / `StateFlow` / `Array` 等 19 种接收者的列表，首次 1～180 ms（要读声明文件），之后 2 ms 以内；nowinandroid 里 `NetworkTopic` 列出 `asEntity` / `asExternalModel` 并补 import；Xvfb 实测弹窗、选中 `filter { }`、补 import。
- 剩下：可空接收者后面的成员变灰。
- 更正（kotlin-binary-library-members）：没有源码的库早就按 `kotlin.Metadata` 生成存根，扩展能列出来，原来这里写的“还列不出来”不对；真正缺的是内置类型的成员等，见那个任务。
