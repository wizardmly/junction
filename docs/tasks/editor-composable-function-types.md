---
id: editor-composable-function-types
title: 编辑器能解析 `@Composable () -> Unit`
features: 编辑器 语法高亮 / 代码折叠
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/editor-composable-function-types
pr: 840
claimed: 2026-12-28
files: vendor/gpui-component/src/highlighter/（highlighter.rs、input_adapter.rs、registry.rs）、src/index/symbols.rs、src/ui/file_editor.rs
---

## 要做什么

语法（tree-sitter-kotlin）把函数类型前注解后的 `(` 当成注解参数，`content: @Composable () -> Unit` 之后整段解析失败。索引那边早就先把这类注解换成空格再解析（`blank_type_annotations`），编辑器没有，nowinandroid + compose-samples 的 738 个文件里有 47 个语法树带错误，折叠会缺。让编辑器的解析用同样的处理。

## 进度

- 2026-12-28：完成。`highlighter.rs` 加 `parse_mask` / `mask_source`（`LanguageRegistry::register_parse_mask`），同步、后台和编辑上下文三处解析都用遮过的文本，遮掉的范围随编辑移动（`follow_edit`），变化的范围用空编辑让增量解析重读。`index/symbols.rs` 的 `kotlin_unreadable`（context parameters + 函数类型注解），`register_grammars` 给 kotlin / kt / kts 注册。高亮走 token colors，不受影响；超大文件走语法查询时这些注解不着色。
- 顺带：`fold_rules` 里调用的尾随 lambda 算一个参数（IntelliJ `shouldFoldCall` 用 `valueArguments`）。
- 加了 `syntax_folds`（给测试用）和 `src/bench.rs` 两个测试。语料核对：出错文件 47 → 1，大括号没有折叠的 11 → 0。

