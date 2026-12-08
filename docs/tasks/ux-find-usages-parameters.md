---
id: ux-find-usages-parameters
title: 参数的 Find Usages 带上调用处的命名参数
features: [Find Usages]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-find-usages-parameters
pr: 433
claimed: 2026-12-08
files: [src/index/special.rs, src/index/service.rs]
---

## 要做什么

IntelliJ 里参数的 Find Usages 除了函数体里的用处，还列出各调用处的命名参数 `f(key = …)`（分组 “Named argument”）；光标在命名参数上按 Alt+F7 找的是被调函数这个参数的用处。现在参数只列函数体里的用处；光标在命名参数上时按名字在全工程搜，混进同名的别的东西。

## 进度

- 2026-12-08：`special.rs` 新增 `function_of_parameter(text, decl)`（参数所在列表前面的函数名，`class Box<T>(` 取 `Box`，`class Repo @Inject constructor(` 取 `Repo`；不在命名的声明里（lambda、for、局部变量）时 None）和 `named_argument_uses(index, root, path, source, decl, lang)`：对参数名跑 `nav::usages`（git grep），只看文件里出现了函数名、名字后面是 `=`（不是 `==`）的，`classify` 是 `NamedArg` 且 `targets` 指回这个参数（路径、行、列都相同）才算，分组 “Named argument”（IntelliJ 的 `KotlinUsageTypes.NAMED_ARGUMENT`），最多看 5000 处。`service.rs` 新函数 `parameter_usages`：声明 + `locals::resolve` 的作用域内用处 + 命名参数；`usages` 里命名参数先解析到被调函数的参数再调它，局部变量 / 参数分支也改用它。实测见 FEATURES。
- 没做：Rename 参数时不改调用处的命名参数（IntelliJ 会改）；Java 没有命名参数，不受影响。
