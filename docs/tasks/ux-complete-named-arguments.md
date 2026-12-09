---
id: ux-complete-named-arguments
title: 体验：Kotlin 调用的括号里补全列出命名实参（`darkTheme =`）
features: "代码补全"
status: done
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

- 2026-12-09：新模块 `src/domain/named_arguments.rs`：`site(text, offset)` 判断光标前的词是不是一个实参的全部（前面是 `(` 或 `,`），用 `parameter_info::call_at` 找所在调用（排除 `if` / `when` / `while` / `for` / `catch` / `this` / `super`，以及已经在 `name = ` 后面的情况），记下其他实参里已写的命名实参和光标前按位置传的个数；`candidates(overloads, site)` 从每个重载的参数（源码写法）取 `name` 和类型（`:` 之后、默认值的 `=` 之前，跳过括号里的），去掉已传的、同名只留一个。`ui/completion.rs` 在 Kotlin 文件里先发 `go_to` 找被调函数的声明，后台读源码用 `parameter_info::declaration_parameters` 取参数（类名调用取构造函数），按 `match_score` 过滤后放在列表最前（索引和语言服务器的结果都一样）。测试：`sites_are_argument_starts`、`candidates_skip_passed_parameters`。Xvfb 实测 nowinandroid 的 `NiaTheme(`。
- 剩下：参数图标（as_icons 里还没有 parameter）；选中后 IntelliJ 会接着弹值的补全。
