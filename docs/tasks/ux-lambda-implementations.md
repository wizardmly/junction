---
id: ux-lambda-implementations
title: Go to Implementation 列出实现 fun interface / 单方法接口的 lambda
features: 第 11 节
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-lambda-implementations
pr: 778
claimed: 2026-12-26
files: src/index/sam.rs, src/index/service.rs, src/ui/workspace/navigation.rs
---

## 要做什么

IntelliJ 的 Go to Implementation 会把转成函数式接口的 lambda 也列出来，Junction 只列类。

## 进度

- 2026-12-26：做完。`index/sam.rs`：按语法树找 `lambda_literal` / `lambda_expression` 转成的类型；传参的情况只认工程里声明的函数，同名函数在那个位置类型不一致就放弃。没做：库函数的参数、赋值、方法引用、gutter。
