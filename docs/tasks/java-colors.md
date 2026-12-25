---
id: java-colors
title: "Java 代码的颜色照 IntelliJ"
features: 编辑器
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/java-colors
pr:
claimed: 2026-12-25
files: [src/index/java_syntax/, src/ui/file_editor.rs]
---

## 要做什么

Java 仍用 tree-sitter 的查询，和 docs/tasks/kotlin-colors.md 之前的 Kotlin 有一样的问题：`true` / `false` / `null` 是常量色而不是关键字色，`super` 是函数色，字段的声明没有颜色，`record` / `var` / `yield` 等上下文关键字不看位置，Javadoc 的标签没有区分，代码没写完时后面的颜色会乱。

用 `index::java_syntax` 的词法和解析结果给颜色，接到 `LanguageRegistry::register_token_colors("java", …)`；照 IntelliJ 的 `JavaHighlightingLexer`、`JavaFileHighlighter` 和 `HighlightNamesUtil`（声明的名字），用 IntelliJ 的 PSI 核对。

## 进度

### 2026-12-25

- 认领。
