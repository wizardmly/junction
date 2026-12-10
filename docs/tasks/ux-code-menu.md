---
id: ux-code-menu
title: 主菜单加 Code 和 Refactor 菜单（照 AS 的 CodeMenu / RefactoringMenu）
features: 主菜单
status: done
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

- 2026-12-10：做完。`src/ui/workspace/menu.rs` 在 Navigate 后面加 Code 和 Refactor 两个子菜单，每一项用 `editor_command`（聚焦打开的编辑器再派发动作，显示当前 keymap 的第一个快捷键，没有编辑器时灰掉）；`file_editor.rs` 把 `overrides` 模块改成 `pub(crate)`，菜单才能引用 Override / Implement Methods 动作。
- Linux（Xvfb）实测：两个菜单和子菜单显示正确、快捷键和 keymap 一致；Code › Generate… 派发到编辑器（光标在类外时提示 “Generate works inside a class”）。
- 没做（以后另开任务）：Code 里的 Inspect Code… / Code Cleanup…（现在只在 Project 视图右键里，需要按当前文件开范围对话框）、Insert / Save as Live Template…、Auto-Indent Lines、Expand / Collapse Recursively 和 Expand to Level；Refactor 里的 Refactor This…、Move、Copy、Pull Up / Push Down、Introduce Field。
