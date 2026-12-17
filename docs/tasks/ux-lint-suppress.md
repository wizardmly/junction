---
id: ux-lint-suppress
title: 布局 Lint 提示的 Suppress 快速修复（Add tools:ignore）
features: 19. Android 资源、M7 编辑器问题高亮
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-lint-suppress
pr: 623
claimed: 2026-12-17
files: src/domain/layout_inspections.rs, src/domain/xml_value_completion.rs
---

## 要做什么

照 AS：布局里每条 Lint 警告（HardcodedText、ContentDescription、SpUsage、SmallSp、PxUsage）的 Alt+Enter 里，在本来的修复后面加 “Suppress: Add tools:ignore="HardcodedText" attribute”：

- 元素没有 `tools:ignore` 时在最后一个属性后加 `tools:ignore="X"`（属性各占一行时另起一行）；已有时在值后面追加 `,X`。
- 根标签没声明 `xmlns:tools` 时一起加上 `xmlns:tools="http://schemas.android.com/tools"`（和加 `xmlns:app` 一样的位置规则）。

## 进度

- 2026-12-17：做完。`src/domain/layout_inspections.rs`：`Finding.fix` 改成 `fixes: Vec<QuickFix>`，加 `lint: Option<&'static str>`（Lint issue id）；`check` 每个元素处理完后给它的 Lint 发现追加 `suppress(...)`。`suppress` 把加属性（或追加到已有 `tools:ignore`）和根标签的 `xmlns:tools` 合成一个编辑（范围从第一个插入点到最后一个），撤销一步回去。`xml_value_completion::xmlns_insertion` 抽出 `namespace_insertion(text, prefix, uri)` 复用。新单测 `suppresses_with_tools_ignore`。
