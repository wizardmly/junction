---
id: surround-with-context
title: Surround With 照 IntelliJ 只在代码块里列语句包裹，补上折叠注释包裹
features: 编辑器 / Surround With
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/surround-with-context
pr: 688
claimed: 2026-12-19
files:
  - src/domain/surround.rs
  - src/index/surround.rs
  - src/ui/file_editor/fixes.rs
---

## 要做什么

在 nowinandroid 的 ForYouViewModel.kt 里选中几个属性声明按 Ctrl+Alt+T，弹窗列出 if / try / while 等语句包裹，
包上就是错的代码。IntelliJ 的 Kotlin / Java 语句包裹只对代码块里的语句（`findStatements` / `findStatementsInRange`），
类成员、文件顶层的声明上不列；任何整行都能用的是 `CustomFoldingSurroundDescriptor` 的
“<editor-fold...> Comments” 和 “region...endregion Comments”，Junction 还没有。

## 进度

### 2026-12-19

- 认领。
- `index::surround::surrounds_statements(lang, text, lines, script)`：从选中行第一个非空白字符往上找，先碰到 Kotlin `statements`
  （函数体、lambda、控制结构的块）/ Java `block`、`constructor_body`、`switch` 分组算语句；先碰到类体、`source_file` / `program`
  不算（.kts 的 `source_file` 算）。`choose_surrounder` 只在算语句时列 `statement_surrounders`。
- `domain::surround`：新 `Surrounder::EditorFold` / `Region`、`FOLDING_SURROUNDERS`，`surround_lines` 里 `surround_with_folding`：
  首行缩进处上下各加一行注释，正文不动，选中 Description（IntelliJ 选中后让你改）。不移动声明。
- 单测 `surrounds_lines_with_folding_comments`、`statements_only_in_code_blocks`。
- 测过：`cargo test --release` 1140 通过，release 构建 12 个警告（和 master 一样）；Linux Xvfb 见 FEATURES。
- 没做：`//region` / `<editor-fold>` 注释区域的代码折叠（IntelliJ 的 CustomFoldingBuilder），可以另开任务。
