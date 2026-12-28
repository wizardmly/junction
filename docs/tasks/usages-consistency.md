---
id: usages-consistency
title: 查找引用 / 重命名和跳转定义对齐
features: [M7]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/usages-consistency
pr:
claimed: 2026-12-28
files: [src/index/nav.rs]
---

## 要做什么

在 nowinandroid / compose-samples 上，对每个项目声明跑 Find Usages（Rename 用同一套判断），和逐个引用的 Go to Declaration 对照：跳转认到这个声明却没列出来（重命名会漏改），或列出来却跳到别处（重命名会改错），都是要修的。

## 进度
