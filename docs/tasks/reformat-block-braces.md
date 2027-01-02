---
id: reformat-block-braces
title: Reformat 时多行代码块的花括号换行
features: Reformat Code
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/reformat-block-braces
pr: 947
claimed: 2027-01-02
files: src/domain/reformat.rs, docs/FEATURES.md
---

## 要做什么

跨多行的代码块（方法、语句、类体、lambda）Reformat 后，`{` 那行的后续代码换到下一行，`}` 单独一行，照 IntelliJ 的 Java / Kotlin 格式化器。现在 `bar(); }`、`list.forEach { foo(it)` 原样不动。

## 进度

- 2027-01-02：`domain/reformat.rs` 的 `break_block_braces`，在 `brace_layout` 之前跑（Java、Kotlin 都走）。花括号配对后只处理开合不在同一行的代码块；`is_array_initializer` 及其嵌套的花括号当数组初始化不动。Kotlin lambda 取 `{` 后最后一个“前面像参数列表”的 `->`（参数类型可以是函数类型），`when (…) {` 不当参数。用 1 万多个真实源码文件跑过这一步，改动的只有本来就没排好的代码和测试数据。单测 1672 通过，Linux Xvfb 实测 Java 文件。
  - 没做：`{{` 双花括号初始化不处理。
