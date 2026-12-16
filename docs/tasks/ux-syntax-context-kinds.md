---
id: ux-syntax-context-kinds
title: 各语言的字符串 / 注释判断补漏：字符字面量、Gradle 单引号串、XML 属性值、YAML 引号串、Groovy / Swift / Bash 插值
features: 49. 编辑器基础操作
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-syntax-context-kinds
pr:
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
