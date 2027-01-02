---
id: inline-keeps-comments
title: "Inline Function 保留函数体里的注释，连同文档注释一起删除声明"
features: 重构
status: done
owner: "Claude（项目线程）/ 替 Megan 干活"
branch: task/inline-keeps-comments
pr: 938
claimed: 2027-01-02
files: [src/domain/inline_function.rs, src/index/inline_function.rs, src/index/inline_field.rs, src/domain/line_edit.rs]
---

## 要做什么

Inline Function 会丢掉函数体里首条语句之前、末条语句之后（含 `return` 那行）的注释；单个 `return` 的函数体里的注释全部丢失。删除声明时函数 / 属性上面的 KDoc / Javadoc 留在原地，挂到下一个声明上。IntelliJ 保留函数体注释，文档注释随声明删除。

## 进度

- 2027-01-02：做完。语句体按花括号内的全部内容取（`index::inline_function::block_plan`），`return` 之后的注释在 `block_call_edit` 里单独成行；单表达式体用 `keep_body_comments` 把注释写进 `plan.expression` 前面（`uses` / `members` 偏移跟着移）；`before_rest` 防止行尾注释吞掉调用处剩下的代码；`domain::line_edit::doc_comment_start` 让文档注释随声明删除；`name_in` 避免把注释里的 `foo(` 当声明名。顺带修了 `= 名字` 的表达式体报 “Selected block should represent an expression”（`introduce::is_expression` 认 `function_body` 下的名字）。
- 单测和 Xvfb 实测（Kotlin 多语句函数，带 KDoc 和注释，Ctrl+Alt+N › Inline All and Remove）通过。

