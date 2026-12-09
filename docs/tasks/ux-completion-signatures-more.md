---
id: ux-completion-signatures-more
title: 体验：补全列表里顶层函数、当前文件成员和扩展函数也照 AS 显示参数和类型
features: "代码补全"
status: claimed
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
