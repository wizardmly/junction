---
id: inline-keeps-comments
title: "Inline Function 保留函数体里的注释，连同文档注释一起删除声明"
features: 重构
status: claimed
owner: "Claude（项目线程）/ 替 Megan 干活"
branch: task/inline-keeps-comments
pr:
claimed: 2027-01-02
files: [src/domain/inline_function.rs, src/index/inline_function.rs, src/index/inline_field.rs, src/domain/line_edit.rs]
---

## 要做什么

Inline Function 会丢掉函数体里首条语句之前、末条语句之后（含 `return` 那行）的注释；单个 `return` 的函数体里的注释全部丢失。删除声明时函数 / 属性上面的 KDoc / Javadoc 留在原地，挂到下一个声明上。IntelliJ 保留函数体注释，文档注释随声明删除。

## 进度
