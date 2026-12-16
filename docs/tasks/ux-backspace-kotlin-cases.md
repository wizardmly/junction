---
id: ux-backspace-kotlin-cases
title: Kotlin 里按 Backspace 对照 IntelliJ 补漏：${} 成对删、空 lambda 整体删、<> 成对删、"""""" 成对删
features: "49. 编辑器基础操作"
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-backspace-kotlin-cases
pr: 592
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

顺带：字符串里 `$` 后输入 `{` 自动补 `}`（IntelliJ 的 KotlinTypedHandler 也这样）。

## 进度

- 2026-12-16：做完。
  - `InputBaseState::kotlin_backspace_range()`（vendor/gpui-base/src/input/base/state.rs），在 `backspace()` 里排在缩进回退之后、通用成对删除之前：`${|}` 删两个大括号（`\$` 转义不算）；`"""|"""` 删六个引号（前后紧挨着还有 `"` 时不算）；`<|>` 前面是标识符或 `fun ` 时连 `>` 删（Kotlin 和 Java）；`{` 是 lambda 时把 `{` 前的空格一起删，后面只隔空白就是 `}` 且整个文件大括号配对时连 `}` 一起删；`{|` 后面直到文件结尾都是空白时照旧只删一个字符（lambdaUnclosedAtEndOfFile）。
  - 模块级 `kotlin_brace_opens_lambda(行里 { 之前的文字)`：只看当前行最后一个 `{`/`}`/`;` 之后（有赋值号就看赋值号之后）的那段，前面是 `(`、`,`、`=`、普通标识符、调用 `foo(…)`、`foo<T>` 算 lambda；`if/for/while/catch/when (…)`、`else/try/finally/do/init/object/companion`、带 `class/interface/object/fun/constructor/init` 的声明、`->` 不算。
  - 模块级 `kotlin_braces_balanced(全文)`：跳过 `//`、可嵌套的 `/* */`、字符串、原始字符串、字符字面量，`${…}` 模板里的大括号按代码算。
  - `auto_close_target()` 里加了 Kotlin 字符串中 `$` 后输入 `{` 补 `}`，走的是已有的自动补全配对记录，所以接着输入 `}` 会跳过、Backspace 会成对删。
  - 坑：测试用的 `CStyleComments` 在引号本身那个位置就返回 String，原始字符串的判断改成看开头引号前一个字符的语境。
  - 对照：IntelliJ Kotlin backspaceHandler 的 22 个用例 11 → 22 全一致。测试 `test_backspace_after_kotlin_backspace_handler_cases`、`test_kotlin_lambda_brace_detection`、`test_kotlin_string_template_brace_auto_closes`。Xvfb 实测（真 tree-sitter 语境）：`foo {| }` → `foo`、`"${|}"` → `"$"`、`"""|"""` 全删、`listOf<|>()` → `listOf()`、`"$|"` 输入 `{a}` → `"${a}"`。
  - 没做：Kotlin 里输入 `<` 自动补 `>`（和比较运算符容易冲突，IntelliJ 要看语法树）。
