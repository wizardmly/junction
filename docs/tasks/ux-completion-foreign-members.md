---
id: ux-completion-foreign-members
title: 体验：补全不再列出当前文件里别的类的成员
features: 代码补全
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-completion-foreign-members
pr: 460
claimed: 2026-12-10
files: src/infra/index_code_model.rs
---

## 要做什么

在 Kotlin / Java 文件的函数体里不带限定地补全（`n`）时，Junction 会把同一文件里别的类的成员也列出来（nowinandroid 的
NiaAppState.kt 里，顶层函数 `rememberNiaAppState` 中输入 `n` 会列出 `NiaAppState.navigationState`），选中后插入的是一个这里访问不到的名字。
AS 不带限定只列：局部变量、外层类（及其 companion object）的成员、顶层声明、能访问的类型。

`IndexCodeModel::file_symbols` 对 Kotlin / Java 只留：顶层声明，外层类的成员，外层类里 companion object 的成员，外层类里直接嵌套的类型。

## 进度

- 2026-12-10：做完。`infra::index_code_model` 新加 `visible_containers(symbols, text, line)`：光标外层的类型（按 `symbols` 的 `Outer.Inner` 写法的完整路径），加上它们里面的具名 companion object（看声明那一行有没有 `companion object`；不具名的 companion 成员在索引里本来就记在外层类下面）。`file_symbols` 对 Kotlin / Java 只留 `container` 为空或在这个列表里的符号。测试 `other_classes_members_need_qualifying`。Linux 实测见 FEATURES.md。
