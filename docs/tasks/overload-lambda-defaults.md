---
id: overload-lambda-defaults
title: 参数默认值里有 lambda 或注释时，重载照样能按实参挑
features: [M7]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/overload-lambda-defaults
pr:
claimed: 2026-12-29
files: [src/index/kotlin_signature.rs, src/index/nav.rs]
---

## 要做什么

Jetchat 里 `Message(authorMe, text, timeNow)` 调的是 data class 的构造器，却跳到同名的 `@Composable fun Message`，颜色也按 Composable。原因：参数列表按逗号切开时不认 `{ }`、字符串和注释，读不出那个函数的参数，它就没有因实参不符被排除。

## 进度
