---
id: kotlin-postfix-for-destructuring
title: Kotlin 后缀补全的 for destructuring（`map.for` → `for ((key, value) in map)`）
features: [Live Templates]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/kotlin-postfix-for-destructuring
pr: 721
claimed: 2026-12-22
files: [src/domain/postfix_templates.rs, src/ui/file_editor/postfix.rs, src/ui/completion.rs, src/index/types.rs]
---

## 要做什么

照 IntelliJ 的 `KotlinForDestructuringPostfixTemplate`：`.for` 用在 Map 上，或者元素是 `Pair` / `Triple` / `IndexedValue` / `Map.Entry` / data class 的集合上时，展开成 `for ((key, value) in map) {}`，每个分量名字是一个模板变量；它在提供者里排在 `for` 前面，所以两个都适用时 Tab 用它，补全弹窗里两个都列出。

## 进度

### 2026-12-22

- 认领。
- `domain::postfix_templates`：`Ty::Destructuring`，`at_kotlin` 返回这个键名下所有适用的模板（`Found.templates`，Tab 用第一个）和分量名；`destructuring` 按类型算分量名；`template` 给每个分量一个变量。
- `index::types::data_class_components`：data class 主构造函数的属性名，到第一个 private / protected 为止（按位置解构，跳过它后面的名字会对错位）；`CodeIndex::data_class_components` 按类名找文件。
- `ui/completion.rs` 的 `postfix_items` 列出全部，命令参数带序号；`expand_postfix(choice, …)` 展开选中的那个。
- IntelliJ 里同键的两个模板并没有选择框：`findApplicableTemplate` 取提供者里第一个适用的（以前文档写错了）。
- 剩下：类型推断不出来的（`mapOf(…)` 直接写、库函数返回值）只有普通 `for`；`.withIndex()` 按写法认。
