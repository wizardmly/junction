---
id: perf-type-position
title: 大文件里补全时少解析一遍整个文件
features: 代码补全
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/perf-type-position
pr: 948
claimed: 2027-01-02
files: src/index/kotlin_syntax/names.rs, src/index/kotlin_syntax/tests.rs, docs/FEATURES.md
---

## 要做什么

Kotlin 补全要先判断光标处是不是写类型名的位置（`in_type`），做法是解析整个文件。`type_may_start` 对 `=`、`(`、`,`、`*` 后面都放行，所以写普通表达式时几乎每次按键都白解析一遍。大文件（2 万行）上占补全后台时间约一成。

## 进度

- 2027-01-02：`names.rs` 的 `type_may_start` 对 `=`（`typealias` 除外）、运算符、新行开头的 `)` / `]` 返回 false；`(` 看它前面能不能写类型（函数类型的括号）；`,` 用 `in_value_parentheses` 往回找未闭合的 `(`。`in_type` 里 `val` / `var` / `fun` 后的名字后面不接 `.` `?` `<` 时直接 false。遇到字符串、注释、`<` 就按原来的做法解析。2 万行文件上用 perf 看，打字时 `names::references` 不再出现，工作线程采样 922 → 789。单测 1672 通过，Linux Xvfb 实测 `val a: Lis` 仍只列类型。
  - 剩下（未做）：`declares` 和 `keywords` 各自对同一段前缀做一次 `reduced` 词法（约 3%）；大头仍是每次按键的增量解析和整树 `declared_in`。
