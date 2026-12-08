---
id: ux-completion-kind-icons
title: 体验：补全列表每项左边显示类 / 函数 / 属性图标
features: "代码补全"
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-completion-kind-icons
pr: 435
claimed: 2026-12-08
files:
  - vendor/gpui-component/src/input/popovers/completion_menu.rs
  - src/ui/completion.rs
---

## 要做什么

Android Studio 的补全列表每一项左边都有种类图标（类、接口、枚举、函数、方法、字段、属性、变量、常量、包），扫一眼就知道是什么。Junction 的补全项只有名字和灰色的容器 / 包名，没有图标。

## 进度

