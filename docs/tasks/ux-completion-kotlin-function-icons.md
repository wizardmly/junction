---
id: ux-completion-kotlin-function-icons
title: 体验：补全里 Kotlin 的 suspend / 抽象 / 扩展函数用 Android Studio 的图标
features: "代码补全"
status: claimed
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
