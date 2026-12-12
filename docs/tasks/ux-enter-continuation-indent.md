---
id: ux-enter-continuation-indent
title: Java / Kotlin 里语句没写完时按 Enter 用续行缩进（Code Style 的 Continuation indent）
features: 编辑器 › 编辑器的缩进单位
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-enter-continuation-indent
pr: 534
claimed: 2026-12-12
files: vendor/gpui-base/src/input/base/state.rs, src/domain/code_style.rs, src/ui/file_editor.rs
---

## 要做什么

IntelliJ 的 Java / Kotlin 格式化器在语句没写完的行后按 Enter，新行加续行缩进（Java 8、Kotlin 4，Code Style 里可改）：
`foo(1,|`、`int x =|`、`a &&|`、`cond ?|`、`"a" +|`、`record R(|`（`JavaEnterActionTest` 的 `testInsideParameterList`、`testEnterBeforeAnnotationOfRecordComponent` 等，
`ALIGN_MULTILINE_*` 默认关）。Junction 现在这些地方新行和上一行同一缩进（`(` 结尾时多一级 4 格）。

## 进度

- 2026-12-12：做完。vendor `state.rs`：新字段 `code_continuation` / `set_code_continuation`；`indent_of_next_line_at` 在 XML 标签之后、`opens_indent` 之前，光标后这行没有别的文字且 `continues_statement(这行, 上一行)` 时加续行缩进。`continues_statement`：行尾 `&&` `||` `?:`、`=`（不是 `==` `!=` `<=` `>=`）、`+ - * / % & | ^`（前面不是 `.` `(` `<`）、前面有空格的 `?`、`.`、`(` `[`，或这行留着没关的括号且以 `,` 结尾而这行不是声明（`fun`，或括号前有类型和名字）；这行以运算符 / `.` 开头、多关了括号、上一行本身就没写完时不算。Junction：`CodeStyle::code_continuation`（Java / Kotlin，Tab 时换算成 Tab），`apply_indent` 里设。
- Linux Xvfb 实测：Java `foo(a,` / `if (a &&` / `record R(` / `int x =` / `"a" +` 后 Enter 新行缩 8 格，`void g(int a,` 后不变；Kotlin `val x =` 后缩 4，`val y: String?` 后不变。
- 没做：声明参数对齐到第一个参数（ALIGN_MULTILINE_PARAMETERS 默认开）；续行写完后（`b);`）下一行退回语句的缩进；`(|)` 里按 Enter 现在拆成三行（IntelliJ Java 是否这样没查实）。
