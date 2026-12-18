---
id: private-member-scope
title: private 成员的 Find Usages / Rename 范围按类算
features: [M7]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/private-member-scope
pr:
claimed: 2026-12-18
files: [src/index/service.rs]
---

## 要做什么

#653 / #654 让 Kotlin / Java 的 `private` 声明只在声明它的文件里找用法、改名。IntelliJ 的使用范围更细：
类的 private 成员只在这个类里（Kotlin：声明它的类，伴生对象的成员算外面那个类；Java：最外层的类）。
同一个文件里另一个类的同名 `.count` 现在还会被列出、被改名。

## 进度
