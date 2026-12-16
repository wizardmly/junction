---
id: perf-syntax-context-tree
title: 智能输入判断字符串 / 注释时复用高亮器的语法树，大文件不再每键全量重解析
features: 49. 编辑器基础操作
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/perf-syntax-context-tree
pr: 596
claimed: 2026-12-16
files: vendor/gpui-component/src/input/syntax_context.rs, vendor/gpui-component/src/highlighter/, vendor/gpui-base/src/input/base/mode.rs, vendor/gpui-base/src/input/editor/highlighting.rs
---

## 要做什么

配对引号 / 括号、跳过右括号、Enter 缩进等智能输入要问“光标在代码、字符串还是注释里”。现在回答它的
`TreeSitterSyntaxContext` 自己另存一棵树，文本一变就不带 InputEdit 从头全量解析，预算 5ms：

- 每敲一个键都要在 UI 线程上全量解析一遍整份文件；
- 文件大到 5ms 解析不完（几千行起）时直接放弃，所有位置都当成“代码”，于是在注释、字符串里打引号、括号也会被配对，
  和 IntelliJ 不一样。

高亮器每次编辑后已经用 InputEdit 增量解析了同一份文本。改成优先用高亮器那棵与当前文本一致的树回答，
树还没跟上（超大文件走后台解析）时在已编辑的旧树上做一次有预算的增量解析，再不行才回退到原来的路径。

## 进度

- 2026-12-16：完成。
  - `InputHighlighter::syntax_contexts(text, offsets)`（gpui-base，默认 `None`）：高亮器自己的树描述的正是 `text` 时由它回答。
    `LayoutMode::syntax_contexts_at` 先问高亮器，`None` 时才用语言的 `SyntaxContextProvider`（原来那条全量解析的路径，现在只在高亮器还没建好、或问的不是当前文本时用到）。
    `EditorLanguage::context_at` 没人用了，删掉。
  - gpui-component：`SyntaxHighlighter` 加 `tree_current`（树是不是 `text` 本身解析完的结果）和 `reparse_timed_out`。
    `syntax_contexts(text, offsets, budget)`：树没跟上（超过 256 KB 只 `edit_tree`，或同步解析超时）时用已编辑的旧树做一次增量解析，
    超时就用已编辑的旧树回答，同一份文本不再重试。分类逻辑和原来共用 `syntax_context_in_tree`。
    `update_edits` 超时后 `parser.reset()`，免得下次解析别的文本时接着上次停下的地方。
  - 适配器 `TreeSitterInputHighlighter::syntax_contexts` 预算 5 ms（`CONTEXT_REPARSE_BUDGET`），和原来的 provider 一样。
  - 测试在 `src/bench.rs`：`syntax_context_follows_edits_in_large_documents`（3000 个方法的 Kotlin 类，只 `edit_tree` 后插入 `"`、`x"`、`// `，注释 / 字符串 / 代码都判断对），
    基准 `bench_syntax_context`（`cargo test --release bench_syntax_context -- --ignored --nocapture`）。gpui-component 自己的单测编不过（缺上游资源文件），所以测试放在 app 里，`syntax_contexts` 因此是 `pub`。
  - 数据（release）：Kotlin 全量解析 700 行 4.75 ms、3500 行 24 ms、2 万行 144 ms；改后编辑后的查询 0.04 / 0.17 / 1.2 ms，7 万行 5 ms 碰预算。
    原来 700 行以上每键白花 5 ms 而且全判成代码；Xvfb 里 master 在 9000 行文件的注释里打 ` (x"` 得到 `(x")`，改后是 `(x"`。
  - 坑：在 vendor/gpui-component 目录里单独 `cargo test` 会用 crates.io 的 gpui-base，编不过；要从仓库根目录跑。
