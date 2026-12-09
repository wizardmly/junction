---
id: ux-completion-signatures-more
title: 体验：补全列表里顶层函数、当前文件成员和扩展函数也照 AS 显示参数和类型
features: "代码补全"
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-completion-signatures-more
pr: 456
claimed: 2026-12-09
files:
  - src/infra/index_code_model.rs
  - src/ui/completion.rs
  - src/index/presentation.rs
  - src/domain/completion.rs
  - src/usecase/complete_code.rs
---

## 要做什么

接 `ux-completion-member-signatures`（只做了 `x.` 列出的成员）。剩下：

- 当前文件自己的成员和声明（`IndexCodeModel` 里 `Scope::Member` / `Scope::File` 的候选，来自正在编辑的文本）也带参数和类型；
- 项目和库的顶层函数：AS 写 `name(params)` 再跟灰色 ` (包名)`，右侧是返回类型；现在右侧是包名；
- 扩展函数：尾巴是 ` for Receiver in 包名`（IntelliJ `TailTextProvider`）。

## 进度

- 2026-12-09：做完。
  - `index::presentation::completion_texts` 返回 `CompletionText { params, ty, receiver }`，多了扩展的接收者类型（函数和 `val String.size` 这种扩展属性）。
  - `infra::index_code_model`：`describe(candidate, text, package)` 拼尾巴，照 IntelliJ `TailTextProvider.getContainerPresentation`：成员只写参数；顶层非扩展写参数 + ` (包名)`；扩展写参数 + ` for 接收者` + ` in 所属类或包名`。`describe_type` 给顶层类写 ` (包名)`。`file_symbols` 用正在编辑的文本算一次 `completion_texts`；项目和库的 `declarations` 先记下 `Candidate::source`（路径, 行），`complete_code::complete` 排好序后调新加的 `CodeModel::describe`，只给列出的那些读声明（按文件和 mtime 缓存）。
  - `domain::completion::Candidate` 加 `source`；`CodeModel::describe` 默认什么都不做。
  - 补全菜单（vendor `completion_menu.rs`）：名字 + 尾巴放在可收缩的容器里，尾巴太长用省略号截断，右侧类型不再被挤出去（Xvfb 实测 `Topic` 列出的 `TopicSelection(onboardingUiState: …` 后面仍有 `Unit`）。
  - 测试 `top_level_declarations_show_their_package_and_receiver`（库里的顶层函数、扩展、类，和当前文件的顶层函数），`completion_writes_parameters_with_names_and_the_type_at_the_right` 加了扩展的两行。
  - 没做：局部变量和参数的类型（AS 右侧写类型，要推断）；构造函数候选的参数。
