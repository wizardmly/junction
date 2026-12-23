---
id: data-class-copy
title: data class 的 copy() 补全、跳转和类型推断
features: [代码补全, Go to Declaration, 类型推断]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/data-class-copy
pr:
claimed: 2026-12-23
files: [src/index/data_class.rs, src/index/nav.rs, src/index/kotlin_types.rs, src/infra/index_code_model.rs]
---

## 要做什么

- `topic.` 的补全里没有 `copy(…)`，`topic.copy(name = "a").` 后面推不出类型：编译器生成的 `copy` 不在索引里。
- 对 `copy` 按 Ctrl+B 会跳到 Kotlin 标准库某个函数里的局部函数 `copy`（PathRecursiveFunctions.kt）。IntelliJ 跳到 data class。别的文件里函数内部的局部声明本来就不该是目标。

## 进度

### 2026-12-23

- 认领。
