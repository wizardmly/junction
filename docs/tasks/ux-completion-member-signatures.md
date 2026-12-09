---
id: ux-completion-member-signatures
title: 体验：补全列表里的成员照 AS 显示参数和类型
features: "代码补全"
status: done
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

- 2026-12-09：成员补全做完。
  - `index::presentation::completion_texts(lang, text)`：Kotlin / Java 文件里每个成员的（参数尾巴, 类型），按名字所在行和名字索引。Kotlin 函数 `(name: Type, vararg name: Type, name: Type = ...)`（照 `CompletionShortNamesRenderer.renderFunctionParameter`），返回类型照结构视图的规则（块体或没有函数体是 `Unit`，`= expr` 留空）；属性和构造器里的 `val` 是写出来的类型；Java 方法 `(int index, String... rest)` 和返回类型，字段是类型。
  - `domain::completion::Candidate` 加 `tail`、`type_text`（读过声明但类型靠推断时是空字符串，界面据此不再显示所属类名）。`infra::index_code_model::members` 给每个候选填上，声明文件按（路径, mtime）缓存在静态表里，满 64 个清空。
  - `ui/completion.rs`：有签名的候选，`label` 只写名字（不再是 `name()`），参数和类型放进 LSP 的 `label_details`（detail / description），`detail`（斜体所属类）留空。插入不变，仍是 `name($0)`。
  - `vendor/gpui-component/.../completion_menu.rs`：`label_details.detail` 紧跟名字、灰色；`description` 右对齐、灰色；选中行用前景色的 75%。
  - 测试 `completion_writes_parameters_with_names_and_the_type_at_the_right`、`members_carry_their_parameters_and_type`。Xvfb 实测 nowinandroid `ForYouScreen.kt` 里 `viewModel.`：`updateTopicSelection(topicId: String, isChecked: Boolean)  Unit`、`feedState  StateFlow<NewsFeedUiState>`。
  - 没做：当前文件自己的成员和局部候选、顶层函数（右侧现在是包名）的参数；扩展函数的 “for Receiver in 包”；类型推断。
