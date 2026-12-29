---
id: overload-lambda-defaults
title: 参数默认值里有 lambda 或注释时，重载照样能按实参挑
features: [M7]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/overload-lambda-defaults
pr: 853
claimed: 2026-12-29
files: [src/index/kotlin_signature.rs, src/index/nav.rs]
---

## 要做什么

Jetchat 里 `Message(authorMe, text, timeNow)` 调的是 data class 的构造器，却跳到同名的 `@Composable fun Message`，颜色也按 Composable。原因：参数列表按逗号切开时不认 `{ }`、字符串和注释，读不出那个函数的参数，它就没有因实参不符被排除。

## 进度

2026-12-29：完成。
- `kotlin_signature::split`：默认值的 lambda、字符串、字符、注释里的逗号不再切开参数；默认值里带空格的 `<` 当比较。
- 两个真实项目的跳转对照：变了 50 处，全部变对（`Message(…)` 只跳 data class，具名实参跳到它的属性），没有别的变化；颜色同步从 Composable 色变成普通构造调用色。
