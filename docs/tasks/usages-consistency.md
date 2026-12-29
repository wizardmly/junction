---
id: usages-consistency
title: 查找引用 / 重命名和跳转定义对齐
features: [M7]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/usages-consistency
pr: 849
claimed: 2026-12-28
files: [src/index/nav.rs, src/index/special.rs]
---

## 要做什么

在 nowinandroid / compose-samples 上，对每个项目声明跑 Find Usages（Rename 用同一套判断），和逐个引用的 Go to Declaration 对照：跳转认到这个声明却没列出来（重命名会漏改），或列出来却跳到别处（重命名会改错），都是要修的。

## 进度

2026-12-29：完成。核对方法：语料上把每个引用的跳转结果反过来当“这个声明的用处”，和 `usages_with` + `retain_same` 对照。修前漏 0、多算 53，修后都是 0。
- `SameSymbol::other_at`：声明那一行只放过声明名本身（`fun Post(post: Post)` 的类型以前算函数的用处）；只认到旁边另一个重载的调用不算。
- `SameSymbol::related`：两个文件的模块互相看不见时，同名类是两个类（mobile / wear 同包同名）。
- `special::takes_arguments`：命名参数的被调方只能是函数或类（以前落到同名属性、枚举项上，再往外找到某个构造参数）。

剩下：核对只覆盖 Kotlin；Java、XML 里的用处没核对。
