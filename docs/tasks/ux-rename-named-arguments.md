---
id: ux-rename-named-arguments
title: 重命名参数时连调用处的命名参数一起改
features: [Rename]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-rename-named-arguments
pr: 434
claimed: 2026-12-08
files: [src/index/service.rs]
---

## 要做什么

Kotlin 参数的 Rename（Shift+F6）只改函数里的声明和用处，调用处写了 `deepLinkKey = …` 的命名参数不改，改完调用就编译不过。IntelliJ 会一起改。光标在命名参数上按 Shift+F6 时，应该重命名被调函数的这个参数，现在是按名字全工程找。

## 进度

- 2026-12-08：`IndexService::rename_target`：先看 `special::Special::NamedArg`，在后台解析到被调函数的参数（`special::targets`），读那个文件，取 `locals::resolve` 的用处加上 `special::named_argument_uses`（#433 加的）；局部变量分支里，`special::function_of_parameter` 认出是命名声明的参数时同样在后台加上命名参数，kind 改为 "parameter"（对话框 Rename Parameter）。新辅助函数 `local_occurrences`、`named_argument_occurrences`。实测见 FEATURES。
