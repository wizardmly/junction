---
id: completion-recall
title: 代码里实际写的名字补全给得出来
features: [M7]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/completion-recall
pr:
claimed: 2026-12-29
files: [src/index/locals.rs, src/infra/index_code_model.rs]
---

## 要做什么

在 nowinandroid / compose-samples 上，对每个能跳到项目声明或局部变量的名字，只敲前两个字母要补全，看实际写的那个名字在不在列表里、排第几。给不出来的是要修的。

## 进度
