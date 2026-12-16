---
id: ux-syntax-context-kinds
title: 各语言的字符串 / 注释判断补漏：字符字面量、Gradle 单引号串、XML 属性值、YAML 引号串、Groovy / Swift / Bash 插值
features: 49. 编辑器基础操作
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-syntax-context-kinds
pr: 600
claimed: 2026-12-16
files: vendor/gpui-component/src/input/syntax_context.rs, src/bench.rs
---

## 要做什么

智能输入（配对、跳过、Enter）先按语法树判断光标在代码、字符串还是注释里，分类只看节点名里有没有 `string` / `comment`。
用探针在 20 种语言的样例里逐个位置核对，判断错的有：

- 字符字面量 `'x'`（Kotlin、Java、C、Rust 的 `character_literal` / `char_literal`）当成代码；
  Groovy 语法是照 Java 写的，单引号字符串也是 `character_literal`，于是 build.gradle 里 `id 'java|'` 整段当成代码。
- XML 属性值（`AttValue`）、YAML 的 `double_quote_scalar` / `single_quote_scalar` 当成代码。
- Groovy GString 的 `${…}`（语法里只有一整段 `string_fragment`）、Swift 的 `\(…)`（`interpolated_expression` 只包表达式）、
  Bash 的 `"$(…)"`（`command_substitution`）里面当成字符串。

## 进度

- 2026-12-16：完成。
  - `vendor/gpui-component/src/input/syntax_context.rs`：
    - `classify`：`command_substitution` 算代码；`character_literal`、`char_literal`、`AttValue`、`*quote_scalar` 算字符串。
      “光标正好在开头算外面”的名单加上这些节点和 Swift 的 `line_string_literal` / `multi_line_string_literal`。
    - `inside_kotlin_interpolation` 改成 `inside_interpolation(literal, text, offset, language)`：遍历全部子节点（含匿名的 `\(`、`)`），
      Kotlin 的 `${}` 空模板按字符认只在 Kotlin 用；Groovy 双引号串从开头扫到光标，数 `${` 和大括号深度。
    - 分类要知道语言：`TreeSitterSyntaxContext` 存语言名，`syntax_context_in_tree` 多一个 `language` 参数，高亮器传自己的 `language`。
  - `src/ui/file_editor.rs` 的 `register_grammars` 改成 `pub(crate)`（测试要注册 app 自己加的语法：Groovy、Swift、XML…）。
  - 测试 `src/bench.rs` 的 `syntax_context_across_languages`：9 种语言的样例，`§S` / `§C` / `§M` 标出每个位置应是字符串 / 代码 / 注释。
  - 探针还发现：Kotlin 里 `val c = 'x'` 下一行的 `/*  */`（只有空格）被解析成零长度的 `multiline_comment`，正常内容的块注释没问题，没处理。
    光标正好在注释开头（`|// x`、`|<!--`）算注释，和原来一样，没改。
