---
id: completion-private-members
title: 补全不列别的文件里类的 private 成员
features: "代码补全（Ctrl+Space）"
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/completion-private-members
pr: 678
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
- `presentation::CompletionText` 多一个 `private`（`declared_private`：名字所在的函数 / 属性 / 构造参数 / 方法 / 字段声明的 `modifiers` 里有 `private`）。
- `IndexCodeModel::members`（只用于 `x.` 后面的成员）跳过 `private` 且声明文件不是当前文件的成员。
- 测试：`a_java_value_reaches_instance_members_and_a_type_name_its_static_ones` 里 `repo.` 不再有 private 的 `id`；`a_kotlin_value_reaches_instance_members_and_a_type_name_its_companion` 加了 private 属性、构造参数、函数，别的文件看不到、本文件看得到。
- nowinandroid Xvfb 实测：`viewModel.` 从 13 项变成 9 项，private 的 4 个不见了。
- 剩下：同一文件里别的类的 private 成员（`members` 不知道光标在哪个类里）、`protected`、第二次 Ctrl+Space 列出够不着的成员。
