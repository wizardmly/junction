---
id: reformat-backticks-generics
title: Reformat 不再改坏反引号名字和小写限定名的类型实参
features: 编辑器代码分析
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/reformat-backticks-generics
pr: 838
claimed: 2026-12-28
files: src/domain/reformat.rs
---

## 要做什么

在 nowinandroid / compose-samples 上跑 Reformat 发现：`build.gradle.kts` 里的 `` `kotlin-dsl` `` 被改成 `` `kotlin - dsl` ``（构建会失败；反引号测试名里的运算符同样会被改，改掉函数名），`configure<com.diffplug.…>` 被改成 `configure < com.diffplug.…>`。

## 进度

- 2026-12-28：完成。`domain/reformat.rs`：`scan` 把反引号里的内容标成非代码（只有两个反引号是代码）；`comparison` 先用 `type_argument_angle` / `type_arguments_end` 排除类型实参。
- 语料核对（nowinandroid + compose-samples，738 个文件）：格式化后没有新的语法错误，二次格式化稳定；除缩进外只剩 `val x :` 补正和超长行换行。其余缩进差异（二元运算符续行 8、`when` 换行的 `->` 缩进一级、命名参数换行缩进一级）对照 IntelliJ 源码是默认行为。
