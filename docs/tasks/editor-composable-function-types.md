---
id: editor-composable-function-types
title: 编辑器能解析 `@Composable () -> Unit`
features: 编辑器 语法高亮 / 代码折叠
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/editor-composable-function-types
pr:
claimed: 2026-12-28
files: vendor/gpui-component/src/highlighter/（highlighter.rs、input_adapter.rs、registry.rs）、src/index/symbols.rs、src/ui/file_editor.rs
---

## 要做什么

语法（tree-sitter-kotlin）把函数类型前注解后的 `(` 当成注解参数，`content: @Composable () -> Unit` 之后整段解析失败。索引那边早就先把这类注解换成空格再解析（`blank_type_annotations`），编辑器没有，nowinandroid + compose-samples 的 738 个文件里有 47 个语法树带错误，折叠会缺。让编辑器的解析用同样的处理。

## 进度
