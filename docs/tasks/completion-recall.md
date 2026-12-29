---
id: completion-recall
title: 代码里实际写的名字补全给得出来
features: [M7]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/completion-recall
pr: 850
claimed: 2026-12-29
files: [src/index/locals.rs, src/infra/index_code_model.rs]
---

## 要做什么

在 nowinandroid / compose-samples 上，对每个能跳到项目声明或局部变量的名字，只敲前两个字母要补全，看实际写的那个名字在不在列表里、排第几。给不出来的是要修的。

## 进度

2026-12-29：完成。量法：语料上每个能跳到项目声明或局部变量的名字（抽一半，约 1.3 万处），留前两个字母跑 `complete_code::complete`，看原名在不在列表里。修前局部变量漏 31 处、枚举项 / 常量漏 20 处，修后为 0。
- `locals::visible_in`：Kotlin 类的不带 `val` 的构造参数在属性初始化、`init`、父类实参里给出（判断复用 `width_at`）。
- `seen_declarations`：`import a.Theme.ANDROID`、`import a.D.Companion.X` 这样按名导入的成员给出；`describe` 不再丢掉没有 `CompletionText` 的枚举项。

剩下的漏项看下来是库里的名字（语料没装库源码）和靠库函数推类型的接收者（`remember { }`、`collectAsStateWithLifecycle`），没处理。`import a.Theme.*` 通配导入的成员还不给。
