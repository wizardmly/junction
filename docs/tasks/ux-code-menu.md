---
id: ux-code-menu
title: 主菜单加 Code 和 Refactor 菜单（照 AS 的 CodeMenu / RefactoringMenu）
features: 主菜单
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-code-menu
pr: 474
claimed: 2026-12-10
files: src/ui/workspace/menu.rs（Code、Refactor 子菜单）, src/ui/file_editor.rs（overrides 模块改 pub(crate) 一行）
---

## 要做什么

照 IntelliJ 的 CodeMenu 和 RefactoringMenu（LangActions.xml），在主菜单 Navigate 后面加 Code 和 Refactor，只放 Junction 已经有的编辑器命令：

- Code：Override Methods… / Implement Methods… / Generate…；Code Completion ▸ Basic；Surround With… / Unwrap/Remove…；Folding ▸（Expand / Expand All / Collapse / Collapse All）；Comment with Line / Block Comment、Reformat Code、Reformat File…、Optimize Imports、Rearrange Code；Move Statement / Element / Line。
- Refactor：Rename… / Change Signature…；Extract/Introduce ▸（Variable… / Constant… / Parameter… / Method…）；Inline…；Safe Delete…。
- 都在打开的编辑器里执行，显示当前 keymap 的快捷键，没有编辑器时灰掉（用 #472 的 `editor_command`）。

## 进度
