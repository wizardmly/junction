---
id: ux-completion-kotlin-function-icons
title: 体验：补全里 Kotlin 的 suspend / 抽象 / 扩展函数用 Android Studio 的图标
features: "代码补全"
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-completion-kotlin-function-icons
pr: 444
claimed: 2026-12-09
files:
  - src/index/symbols.rs
  - src/domain/completion.rs
  - src/infra/index_code_model.rs
  - src/ui/completion.rs
  - assets/as-icons/src/
---

## 要做什么

IntelliJ 的 `KotlinIconProvider` 给函数分了几种图标：`suspend` 成员函数是 SUSPEND_METHOD、顶层 `suspend` 函数是 SUSPEND_FUNCTION，抽象成员（`abstract`、接口里没函数体的）是平台的抽象方法图标，扩展函数一律用 Function 图标（抽象的扩展函数用 ABSTRACT_EXTENSION_FUNCTION）。Junction 的补全里 Kotlin 成员函数都是普通方法图标，顶层函数都是普通函数图标。

## 进度

- 2026-12-09：做完。
  - 图标：从 IntelliJ 拷了 Kotlin 的 `suspendFunction`、`suspendMethod`、`abstractExtensionFunction` 和平台新 UI 的 `nodes/methodAbstract`（含 `_dark`），生成 `as_icons::SUSPEND_FUNCTION` / `SUSPEND_METHOD` / `ABSTRACT_EXTENSION_FUNCTION` / `METHOD_ABSTRACT`。
  - 索引：`index/symbols.rs` 给 Kotlin 函数的 `Symbol.detail` 记空格分隔的 `abstract` / `suspend` / `extension`（抽象 = 有 `abstract` 修饰符，或成员函数没有函数体；扩展 = 名字前有 `.`，新函数 `is_extension`）。项目、库索引的 `CACHE_VERSION` 各加一。
  - 补全：`domain::completion::Candidate` 的 `read_only` 换成 `flavor: Flavor { read_only, suspend, is_abstract, extension }`；`infra/index_code_model.rs` 的 `flavor()` 从 detail 读出来；`ui/completion.rs` 的 `flavor_icon` 照 KotlinIconProvider 的优先级选图标（扩展 > suspend > 抽象），放进补全项 `data` 的 `junction_flavor_icon`。
  - 测试：`kotlin_functions_keep_their_flavor`（symbols）、`members_carry_their_kotlin_flavor`（index_code_model）。
  - 没做：语言服务器给的候选还是按 LSP 种类画。
