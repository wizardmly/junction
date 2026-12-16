---
id: ux-kotlin-template-context
title: Kotlin 字符串模板 ${…} 里面按代码处理（配对、Enter 缩进），不再当成字符串
features: 49. 编辑器基础操作
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-kotlin-template-context
pr: 599
claimed: 2026-12-16
files: vendor/gpui-component/src/input/syntax_context.rs, src/bench.rs
---

## 要做什么

智能输入按语法树判断光标在代码、字符串还是注释里。tree-sitter-kotlin 把 `${…}` 叫 `interpolated_expression`，
分类只认 `interpolation` / `template_substitution`，于是往上找到 `string_literal`，模板里面整段都当成字符串：
`"${foo(|}"` 打 `(` 不补 `)`，`"${|}"` 按 Enter 不像大括号那样展开（IntelliJ 的 KotlinEnterHandler 测试
`templates/TemplateEntryOpen*`：`"${` 换行 `    |` 换行 `}"`，内容缩进一级）。

改成 `interpolated_expression` 也算代码；光标正好在 `${` 前面（插值的起点）时还算字符串。

## 进度

- 2026-12-16：完成。
  - `vendor/gpui-component/src/input/syntax_context.rs`：`classify` 把 `interpolated_expression` 也算代码；分成代码的插值节点只在严格位于它里面时算（`offset <= start` 或 `>= end` 往上找，落回字符串）。
    tree-sitter-kotlin 里 `interpolated_expression` 只包住表达式，`interpolation_expression_start` / `_end`（`${`、`}`）是 `string_literal` 下的兄弟节点，
    所以在字符串分类（`string_literal`，或 `string_content` 的父节点）时再用 `inside_kotlin_interpolation` 看光标是否夹在一对 `${` / `}` 之间。
    空的 `${}` 解析成 `ERROR`，按光标前是 `${`、后是 `}` 认。
  - 测试 `src/bench.rs` 的 `kotlin_string_template_is_code_inside`（和上一个任务一样，gpui-component 自己的单测编不过，放在 app 里，经 `SyntaxHighlighter::syntax_contexts` 走同一个分类函数）。
  - Xvfb：master 上 `"${foo` 后打 `(1, "x` 得到 `"${foo(1, "x}"`，改后 `"${foo(1, "x")}"`。`"${|}"` 按 Enter 在 master 上已经会展开（按括号走），不变。
  - IntelliJ 测试对照（KotlinEnterHandler `templates/`）：探针用的测试语境实现不认识模板，那 7 个 BAD 是探针的问题；真实程序走 tree-sitter，以 Xvfb 为准。
