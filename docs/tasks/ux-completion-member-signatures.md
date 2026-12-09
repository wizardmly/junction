---
id: ux-completion-member-signatures
title: 体验：补全列表里的成员照 AS 显示参数和类型
features: "代码补全"
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-completion-member-signatures
pr: 455
claimed: 2026-12-09
files:
  - src/index/presentation.rs
  - src/infra/index_code_model.rs
  - src/ui/completion.rs
  - src/domain/completion.rs
  - vendor/gpui-component/src/input/popovers/completion_menu.rs
---

## 要做什么

`viewModel.` 弹出的补全列表里，成员只显示 `updateTopicSelection()` 和灰色斜体的所属类名 `ForYouViewModel`。AS（IntelliJ 的 Kotlin 补全，`CompletionShortNamesRenderer`）在名字后面用灰色写参数 `(topicId: String, isChecked: Boolean)`，右侧写返回类型 `Unit` / 属性类型 `StateFlow<NewsFeedUiState>`，成员不写所属类。

## 进度
