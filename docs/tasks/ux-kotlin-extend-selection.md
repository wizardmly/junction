---
id: ux-kotlin-extend-selection
title: Kotlin 的 Extend Selection（Ctrl+W）照 IntelliJ 的 PSI 和 Selectioner 逐级扩大
features: 编辑器 › 基本编辑操作
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-kotlin-extend-selection
pr: 523
claimed: 2026-12-11
files: src/index/kotlin_selection.rs, src/index/mod.rs, src/ui/file_editor/editing.rs, src/ui/file_editor.rs, docs/FEATURES.md
---

## 要做什么

Xvfb 实测：Kotlin 里光标在 `api.fetch(id)` 的 `fetch` 上按 Ctrl+W，依次选出 `fetch` → `.fetch` → `api.fetch` → `api.fetch(id)`，IntelliJ 是 `fetch` → `fetch(id)` → `api.fetch(id)`。原来的做法按 tree-sitter 的节点逐级扩大，而 tree-sitter-kotlin 的树和 Kotlin 的 PSI 形状不一样（`navigation_suffix`、`call_suffix`、lambda 的 `statements`、注释不归声明等），整行、语句组、注释正文这些 IntelliJ 的步骤也都没有。

照 IntelliJ 的 `SelectWordHandler` / `SelectWordUtil` 和 Kotlin 插件 `idea/editor/wordSelection` 下的各个 Selectioner 重写 Kotlin 的 Extend Selection，用 IntelliJ 的测试数据（`plugins/kotlin/idea/tests/testData/wordSelection`，57 组）对照。

## 进度

- 2026-12-11：做完。
  - `src/index/kotlin_selection.rs`：`Psi::build` 把 tree-sitter 树转成 PSI 形状的树（`K` 种类：Call / DotQualified / Block / FunctionLiteral / ParamList / ArgList / TypeRef / SuperTypeList / KDoc …），并补上 Kotlin 编译器的注释绑定（`bind_comments`：上方各行的注释、中间有 KDoc 时从 KDoc 起，同一行后面的注释）和 getter / setter 归属性（`move_accessors`）。`extend(tree, text, sel, caret)` 照 `SelectWordHandler.doSelectWord`：`adjust_caret`、空白处的 `can_whitespace_expand`、从元素往上每层收集 `candidates`，第一层有更小的就停。
  - `candidates` 里依次是 WordSelectioner（带 KotlinWordSelectionFilter，单词按 lexeme 边界切）、LineCommentSelectioner、BlockCommentSelectioner、NaturalLanguageTextSelectioner（`natural_language` / `expand_natural`）、KotlinDocCommentSelectioner、Brackets、CallExpressionWithLambda、InvokedExpression、LabeledReturn、List、StringLiteral、SuperType、Type、EscapedIdentifier、Declaration、CodeBlock、ClassMember、StatementGroup；整行用 `expand_to_whole_line` / `expand_to_whole_lines_with_blanks`，照 `ExtendWordSelectionHandlerBase`。
  - `FileEditor::extend_selection`：Kotlin 文件走新实现；开始扩大时记下各光标位置（`selection_carets`），之后每一步都用原来的位置。其他语言仍是 `index::selection::extend`。
  - 测试：`kotlin_selection::tests::intellij_cases`（18 组 IntelliJ 测试数据）、`grows_like_intellij`；`intellij_test_data`（`#[ignore]`）读 `KT_WS_DIR` 下 IntelliJ 的整个 `wordSelection` 目录对照，57 组全过。
  - 坑：tree-sitter 把 `return@label` 读成 `return@` 一个 token，要拆开；`kotlin_reread` 为分开 when 分支塞进去的 `;` 落在空白上，建树时丢掉；`Bar2<Bar3>?` 这种父类型读成 ERROR，按父类型列表处理。
  - Linux 实测（Xvfb）：`val user = api.fetch(id) ?: return null` 里光标在 `fetch` 上，Ctrl+W 依次 `fetch` → `fetch(id)` → `api.fetch(id)` → `api.fetch(id) ?: return null` → 整条声明 → 整行；`.mapNotNull { it.email }` 里依次 `email` → `it.email` → `{ it.email }` → `mapNotNull { it.email }` → 整个链。
  - 没做：编辑器里光标本身还是落在选区末尾（IntelliJ 光标留在原处，选区围着它长），这里的编辑器选区只能以光标为一端；Java 等其他语言还没照 IntelliJ 的 Selectioner 重写，可以另开任务。
