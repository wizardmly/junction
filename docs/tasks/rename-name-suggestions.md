---
id: rename-name-suggestions
title: 在编辑器里改名时弹出候选名字列表
features: [在编辑器里改名]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/rename-name-suggestions
pr: 700
claimed: 2026-12-20
files: [src/domain/name_suggestions.rs, src/index/name_suggestions.rs, src/ui/file_editor/rename_in_place.rs, src/ui/file_editor/templates.rs, src/ui/completion.rs]
---

## 要做什么

IntelliJ 在编辑器里改名（`VariableInplaceRenamer`）时，名字下方弹出候选名字列表（`MyLookupExpression`，名字来自 `KotlinNameSuggestionProvider`）。Junction 改名时没有这个列表，打字时还会弹出代码补全。

## 进度

### 2026-12-20

- 认领。
- 做完。`domain::name_suggestions::suggest(name, ty, kotlin)`：`getCamelNames`（去掉 get/is/set 前缀，按大写字母切出后缀，名字小写开头时首字母小写，`class` → `clazz`，关键字去掉）加 `type_names(ty)`（`suggestTypeNames`：基本类型和 Unit 不出、String / CharSequence、函数类型、Iterable / 集合 / Array 的元素类型复数、基本类型数组、其他类按 `suggestClassNames` 取词尾）。`index::name_suggestions::suggestions(lang, text, places, classes)` 在名字的各处里找到声明：Kotlin 的 `variable_declaration`（写了类型就读 `: Type`，没写看初始化表达式的 `introduce::kotlin_type` 或 `types::type_of`）、`parameter` / `class_parameter` / `lambda_parameter`、`function_declaration`（返回类型）；Java 的 `variable_declarator` / `formal_parameter` / `method_declaration` 的 type 字段。
- UI：`FileEditor::rename_in_place` 用 `start_template_with_lookup` 把候选名交给模板现有的 lookup（`render_template_lookup`，上下键 `lookup_step`）。`templates.rs` 的 `lookup(cx)` 在改名时按输入过滤（输入不是原名也不是候选之一时只留前缀匹配的，大小写不敏感），`rename_lookup_choice` 是过滤后的第一个，高亮并在 `rename_enter` 里先填进去再完成。
- 改名时打字会弹出代码补全盖住列表（IntelliJ 不会）：`IndexCompletion.quiet: Rc<Cell<bool>>`，`FileEditor::render` 里按 `renaming()` 设置，`is_completion_trigger` 在它为真时不弹；Ctrl+Space 照旧。
- 单元测试 `suggests_names_like_intellij`（含 IntelliJ 测试数据 byReturnType.kt 的结果）、`finds_the_declared_type`。Linux Xvfb 实测见 FEATURES.md。
- 剩下的：作为调用实参的局部变量加参数名（`getNameForArgument`，要解析调用）；名字和同作用域已有的冲突时加序号（IntelliJ 的 validator）；IntelliJ 的 lookup 还支持驼峰匹配（`sS` 匹配 `stateFlow`），这里只做前缀匹配。
