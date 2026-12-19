---
id: completion-inferred-types
title: 补全列表给没写类型的属性 / 表达式体函数显示推断出的类型
features: [M7]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/completion-inferred-types
pr: 683
claimed: 2026-12-19
files: [src/index/presentation.rs]
---

## 要做什么

补全列表右侧的类型只取写出来的类型，`val count = 0`、`val repo = Repo<Int>()`、`fun make() = Repo()` 这类留给推断的什么都不显示；AS 的补全显示推断出的类型（`Int`、`Repo<Int>`）。先按初始化表达式本身能看出的类型补上（字面量、构造调用、`as`、数值运算、字符串拼接，同 Specify type explicitly 用的 `introduce::kotlin_type`）。

## 进度

### 2026-12-19

- 认领。
- 做完。
  - `presentation::completion_texts`：Kotlin `property_declaration` 没写类型时取 `=` 后面那个表达式的 `introduce::kotlin_type`（`by` 委托没有 `=`，不算）；表达式体函数（`fun f() = …`）的返回类型同样。`member_texts`（Structure 等）没改。
  - 测试：`completion_writes_parameters_with_names_and_the_type_at_the_right` 加了推断的几种和推不出的（调用、`by lazy`）；`members_carry_their_parameters_and_type` 的 `inferred` 改成 Int。
  - 测过：`cargo test` 1136 通过，release 构建 11 个警告（和 master 一样）；Linux Xvfb 实测（perfproj 临时文件，`i.` 列出 count Int、label String、make() Holder<String>、repo Holder<Int>）。
  - 没做：要靠调用的声明推断的类型（可用 `types::type_of` + 索引的 `Classes`，但补全文字是按文件缓存、不带索引算的）；构造调用没写类型实参时只显示类名（`Holder(1)` → Holder，AS 是 Holder<Int>）。
