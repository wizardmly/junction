---
id: nav-local-names
title: 命名参数和软关键字局部变量的跳转、重命名
features: [M2]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/nav-local-names
pr:
claimed: 2026-12-28
files: [src/index/special.rs, src/index/locals.rs, src/index/nav.rs, src/index/symbols.rs, src/index/kotlin_types.rs]
---

## 要做什么

在 nowinandroid / compose-samples 上逐个名字试 Go to Declaration 发现的问题：

- `f(x = 1)` 的 `x` 只能指 f 的参数：现在库函数的命名参数会跳出一堆同名属性，重命名 / 查找引用同名构造参数时还会把它们和别的类的命名参数一起改掉；
- 叫 `data`、`value`、`open` 这类软关键字的局部变量 / 参数认不出来；
- `x::member` 里的 `x` 认不出来；
- 几个模块有同名函数时，lambda 参数的类型是随机挑的。

## 进度
