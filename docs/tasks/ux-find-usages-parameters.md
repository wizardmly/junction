---
id: ux-find-usages-parameters
title: 参数的 Find Usages 带上调用处的命名参数
features: [Find Usages]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-find-usages-parameters
pr:
claimed: 2026-12-08
files: [src/index/special.rs, src/index/service.rs]
---

## 要做什么

IntelliJ 里参数的 Find Usages 除了函数体里的用处，还列出各调用处的命名参数 `f(key = …)`（分组 “Named argument”）；光标在命名参数上按 Alt+F7 找的是被调函数这个参数的用处。现在参数只列函数体里的用处；光标在命名参数上时按名字在全工程搜，混进同名的别的东西。

## 进度
