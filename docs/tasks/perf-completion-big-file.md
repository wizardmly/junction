---
id: perf-completion-big-file
title: 性能：大文件里打字时的补全、收集声明
features: 性能
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/perf-completion-big-file
pr: 744
claimed: 2026-12-24
files: src/index/symbols.rs, src/index/presentation.rs, src/infra/index_code_model.rs
---

## 要做什么

9800 行的 Kotlin 文件里每敲一个键，后台约 60 ms CPU，其中补全 49 ms：

- 本文件的声明从头收集两遍（`file_symbols` 没用 `extract_shared`）；
- `completion_texts` 给整个文件的每个声明算参数和类型，用到的只有光标外面的类和顶层的；
- `symbols::Walker` 每个语法节点都按名字比一遍规则、新建一个游标，建索引时也一样。

## 进度

### 2026-12-24

- 认领。
- `symbols::Walker`：规则按语法节点的 `kind_id` 查表（`Kinds`，每种语言建一次），整棵树共用一个 `TreeCursor`。2.4 万个文件（Kotlin、Java、Rust 等）收集声明 14.9 s → 6.1 s，结果逐条和以前相同。
- `presentation::completion_texts` 多了 `row` 参数，走 `reachable`：不进函数体、代码块、初始化块；`row` 是正在编辑的行时，还跳过不包含这一行的类，但包含这一行的函数体照常进去。
- `file_symbols` 改用 `extract_shared`。
- 坑：Kotlin 的 `lambda_literal` 不能跳过。解析器看不懂的类（例如 `object X {` 后面跟着带注解的类），类体会被当成 lambda，跳过就丢掉里面成员的参数。
- 有了名字的伴生对象（`companion object Default`）以前在 `completion_texts` 里没有条目，现在也有，所以私有的不再列出来。
- 顺带：别的函数体里 `object : X { … }` 声明的函数、属性，以及方法体里的局部类，不再出现在补全列表里（没有文字条目的 `Scope::Project` / `Library` 候选在 `describe` 里去掉）。
- 实测（release，9800 行 350 KB 的 Kotlin 文件）：一次补全 58 ms → 27 ms，每敲一个键的后台 CPU 约 60 ms → 40 ms。3333 处真实代码（nowinandroid、IntelliJ 的 Java）的补全列表只差 4 处，都是上一条说的。
- 剩下（没有另建任务）：每键的后台时间里，预读别的文件约 6 ms，本文件的参数文字约 5 ms，局部变量约 4 ms。启动时间和内存没有改。
