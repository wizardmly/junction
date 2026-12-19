---
id: completion-private-members
title: 补全不列别的文件里类的 private 成员
features: "代码补全（Ctrl+Space）"
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/completion-private-members
pr:
claimed: 2026-12-19
files:
  - src/index/presentation.rs
  - src/infra/index_code_model.rs
---

## 要做什么

nowinandroid 实测：ForYouScreen.kt 里输入 `viewModel.`，补全列表列出了 ForYouViewModel 的 private 成员 `analyticsHelper`、`savedStateHandle`、`key`、`shouldShowOnboarding`。Android Studio 第一次补全只列看得见的成员（Kotlin 的 `BasicCompletionSession` 用 `isVisibleFilter`，Java 的 `JavaCompletionContributor` 在 `invocationCount <= 1` 时 `checkAccess`），private 成员在类外不出现。

## 进度

### 2026-12-19

- 认领。
