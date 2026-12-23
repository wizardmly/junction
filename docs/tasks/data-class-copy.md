---
id: data-class-copy
title: data class 的 copy() 补全、跳转和类型推断
features: [代码补全, Go to Declaration, 类型推断]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/data-class-copy
pr: 736
claimed: 2026-12-23
files: [src/index/data_class.rs, src/index/nav.rs, src/index/kotlin_types.rs, src/index/kotlin_signature.rs, src/index/store.rs, src/infra/index_code_model.rs]
---

## 要做什么

- `topic.` 的补全里没有 `copy(…)`，`topic.copy(name = "a").` 后面推不出类型：编译器生成的 `copy` 不在索引里。
- 对 `copy` 按 Ctrl+B 会跳到 Kotlin 标准库某个函数里的局部函数 `copy`（PathRecursiveFunctions.kt）。IntelliJ 跳到 data class。别的文件里函数内部的局部声明本来就不该是目标。

## 进度

### 2026-12-23

- 认领。
- 新文件 `src/index/data_class.rs`：`of(index, class)` 给出 data class 的声明、类型参数和构造参数；文件里自己声明了 `copy` 的不算（从 class 文件读出来的库里本来就写着）。`nav::definitions`、`Infer::callee`、补全的 `copy_of` 都用它。
- `FileEntry::is_local`：没有外层类、但写在另一个声明里面的符号（函数的局部函数、函数里匿名对象的成员）。别的文件的这种符号不再是 Ctrl+B 的目标，补全也用它过滤。
- 对比时顺带修好：`brace_kind` / `tail` 把 `flow.catch { }` 当成 try 的 catch；`qualifier` 把 lambda 和 `when` 分支的 `x ->` 当成 C 的 `x->`，箭头后面换行写的调用推不出接收者。
- nowinandroid 上 10143 个调用和成员名：75 处变了。`copy` 有 22 处到了对的 data class，30 处（Compose、protobuf 的，这台机器上没有这些库）从跳错变成找不到；其余 23 处候选变少或更准。总时间不变（约 11 秒）。
- 没做：`component1()` 的补全；Ctrl+P 标出可省略的参数；在 Windows 上手动试。
