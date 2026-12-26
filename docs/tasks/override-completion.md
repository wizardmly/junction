---
id: override-completion
title: 类体里补全 override
features: 代码补全
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/override-completion
pr:
claimed: 2026-12-26
files: src/usecase/complete_code.rs、src/infra/index_code_model.rs、src/index/overrides.rs、src/domain/completion.rs、src/ui/completion.rs
---

## 要做什么

Kotlin 类体里打 `onCre`，Android Studio 给 `override fun onCreate(savedInstanceState: Bundle?) {...}`，选中写出整个重写；Junction 现在什么也不给。照 IntelliJ 的 `OverrideKeywordHandler`。
