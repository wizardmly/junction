---
id: ux-complete-named-arguments
title: 体验：Kotlin 调用的括号里补全列出命名实参（`darkTheme =`）
features: "代码补全"
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-complete-named-arguments
pr: 438
claimed: 2026-12-09
files:
  - src/domain/named_arguments.rs
  - src/ui/completion.rs
---

## 要做什么

Android Studio 里在 Kotlin 调用的括号里（`NiaTheme(`、`Foo(a, `）打字或按 Ctrl+Space，补全列表最前面是还没传的参数的命名实参 `darkTheme =`、`androidTheme =`，右边是参数类型，选中插入 `darkTheme = `（IntelliJ 的 `NamedArgumentCompletion`）。Junction 的补全没有这些项。

## 进度

