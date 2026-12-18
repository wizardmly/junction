---
id: usages-unsaved-private
title: Find Usages 读没保存的文本，private 声明只在本文件找
features: [M7]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/usages-unsaved-private
pr:
claimed: 2026-12-18
files: [src/index/nav.rs, src/index/service.rs]
---

## 要做什么

Xvfb 实测 Usages.kt：在 `class Counter {` 下面加一行不保存，`private var count` 上 Alt+F7：
- Declarations 里显示 “5 fun inc() { count += 1 }”：行号是新的，行文字是磁盘上旧文件那一行；当前文件的用法按磁盘上的文件找（`git grep`）。
- `count` 是 private 属性，却列出了 Big.kt 里 9 处 `.count`。IntelliJ 里 private 成员的使用范围只在声明它的类 / 文件里。

## 进度
