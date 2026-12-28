---
id: deprecated-rest
title: "过时声明的其余部分：重写、结构窗口、整个项目替换"
features: 编辑器
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/deprecated-rest
pr:
claimed: 2026-12-28
files: [src/index/nav.rs, src/ui/structure_view.rs, src/ui/search_everywhere.rs, src/ui/navigate.rs, src/ui/find_view.rs, src/ui/workspace/navigation.rs]
---

## 要做什么

- 重写了过时的方法：Java “Overrides deprecated method in 'X'”，Kotlin 编译器的 `OVERRIDE_DEPRECATION`。
- 结构窗口、Go to Class 等列表里过时的名字画删除线（先查现在有没有）。
- `ReplaceWith`：整个项目里替换（“Replace usages of 'x' in whole project”）；实参会算两次时照 IntelliJ 先引入局部变量；`a?.old()` 配 `new(this)` 写成 `a?.let { new(it) }`；中缀调用和类型别名；保留用处里的注释。

## 进度

这次只做第二条（列表里的删除线），其余两条留给 docs/tasks/deprecated-override-replace.md。
