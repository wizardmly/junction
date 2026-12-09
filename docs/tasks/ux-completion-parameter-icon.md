---
id: ux-completion-parameter-icon
title: 体验：补全里的参数和命名实参用 Android Studio 的参数图标
features: "代码补全"
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-completion-parameter-icon
pr: 439
claimed: 2026-12-09
files:
  - assets/as-icons/src/parameter.svg
  - src/ui/as_icons_gen.rs
  - src/ui/completion.rs
---

## 要做什么

Android Studio 的补全列表里，函数参数（和命名实参 `name =`）用参数图标（p），局部变量才用变量图标（v）。Junction 两者都画成变量图标，命名实参也是。

## 进度

