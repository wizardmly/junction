---
id: ux-kotlin-template-context
title: Kotlin 字符串模板 ${…} 里面按代码处理（配对、Enter 缩进），不再当成字符串
features: 49. 编辑器基础操作
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-kotlin-template-context
pr:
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
