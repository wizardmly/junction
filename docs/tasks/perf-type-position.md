---
id: perf-type-position
title: 大文件里补全时少解析一遍整个文件
features: 代码补全
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/perf-type-position
pr:
claimed: 2027-01-02
files: src/index/kotlin_syntax/names.rs, docs/FEATURES.md
---

## 要做什么

Kotlin 补全要先判断光标处是不是写类型名的位置（`in_type`），做法是解析整个文件。`type_may_start` 对 `=`、`(`、`,`、`*` 后面都放行，所以写普通表达式时几乎每次按键都白解析一遍。大文件（2 万行）上占补全后台时间约一成。

## 进度
