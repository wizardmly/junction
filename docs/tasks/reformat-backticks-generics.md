---
id: reformat-backticks-generics
title: Reformat 不再改坏反引号名字和小写限定名的类型实参
features: 编辑器代码分析
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/reformat-backticks-generics
pr:
claimed: 2026-12-28
files: src/domain/reformat.rs
---

## 要做什么

在 nowinandroid / compose-samples 上跑 Reformat 发现：`build.gradle.kts` 里的 `` `kotlin-dsl` `` 被改成 `` `kotlin - dsl` ``（构建会失败；反引号测试名里的运算符同样会被改，改掉函数名），`configure<com.diffplug.…>` 被改成 `configure < com.diffplug.…>`。

## 进度
