---
id: kotlin-reference-colors
title: "Kotlin 里调用和引用的颜色照 IntelliJ"
features: 编辑器
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/kotlin-reference-colors
pr:
claimed: 2026-12-25
files: [src/index/kotlin_syntax/, src/index/kotlin_reference_colors.rs, src/theme.rs, src/ui/file_editor.rs, vendor/gpui-component/src/highlighter/]
---

## 要做什么

docs/tasks/kotlin-colors.md 做了不用解析引用就知道的颜色。剩下的要用索引解析（IntelliJ 的 `CallHighlighter`、`VariableReferenceHighlighter`、`TypeHighlighter`、Compose 插件的 `ComposableAnnotator`）：

- 调用现在都是函数色；IntelliJ 里成员函数和构造函数的调用是普通颜色，顶层和扩展函数是斜体，`@Composable` 的调用有自己的颜色。
- 对属性、`var`、类型参数、枚举项的引用用声明的颜色，`var` 的引用也带下划线；注解类的引用是注解色。
- 智能转换的背景色。

不能拖慢输入：在后台算，编辑后旧的颜色跟着文字移动。

## 进度

### 2026-12-25

- 认领。
