---
id: ux-backspace-kotlin-cases
title: Kotlin 里按 Backspace 对照 IntelliJ 补漏：${} 成对删、空 lambda 整体删、<> 成对删、"""""" 成对删
features: "49. 编辑器基础操作"
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-backspace-kotlin-cases
pr:
claimed: 2026-12-13
files:
  - vendor/gpui-base/src/input/base/state.rs
  - docs/FEATURES.md
---

## 要做什么

拿 IntelliJ Kotlin 插件的 backspaceHandler 测试数据（KotlinLambdaBackspaceHandler、KotlinStringTemplateBackspaceHandler、KotlinBackspaceHandler、KotlinRawStringBackspaceHandler）对一遍 Junction 的 Backspace，补上最常碰到的几种：

- 字符串模板 `"${|}"` 按 Backspace 把 `{}` 一起删掉；
- 空 lambda `foo {|}`、`foo { | }`、`foo {|\n}` 按 Backspace 把 `{` 前的空白到配对的 `}` 一起删掉（括号不配对时只删空白和 `{`）；
- `foo<|>`、`fun <|>` 按 Backspace 把 `>` 一起删掉；
- `"""|"""` 按 Backspace 把 6 个引号一起删掉。

## 进度
