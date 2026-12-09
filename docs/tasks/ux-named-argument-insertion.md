---
id: ux-named-argument-insertion
title: 体验：Kotlin 命名实参补全按前后文插入（照 IntelliJ 的 NamedArgumentInsertHandler）
features: "代码补全"
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-named-argument-insertion
pr: 443
claimed: 2026-12-09
files:
  - src/domain/named_arguments.rs
  - src/ui/completion.rs
---

## 要做什么

Junction 的 Kotlin 命名实参补全选中后总是插入 `name = `。IntelliJ 的 `NamedArgumentInsertHandler` 会看前后文：后面已经有 `=`（在改一个命名实参的名字）就只插名字；后面紧跟着一个命名实参、中间没逗号，就插 `name = , ` 并把光标放在逗号前；前面紧挨着 `,` 时先补一个空格；参数名是 Kotlin 关键字时加反引号。选中后 IntelliJ 不会自动再弹补全（之前记的“没做”不是 AS 的行为）。

## 进度
