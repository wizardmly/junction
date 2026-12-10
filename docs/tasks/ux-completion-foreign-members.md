---
id: ux-completion-foreign-members
title: 体验：补全不再列出当前文件里别的类的成员
features: 代码补全
status: claimed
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
