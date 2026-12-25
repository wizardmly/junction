---
id: anonymous-classes
title: 匿名类里的实现跟着改名、出现在实现标记和 Go to Implementation 里
features: 代码导航（实现标记、Go to Implementation、Type Hierarchy）、重构（Rename）
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/anonymous-classes
pr:
claimed: 2026-12-25
files: src/index/anonymous.rs、src/index/symbols.rs、src/index/store.rs、src/index/hierarchy.rs、src/index/nav.rs
---

## 要做什么

给 Java 接口的方法改名时，别的文件里 `new Listener() { … }` 的实现没跟着改，会改坏代码。原因是索引把匿名类（Java `new X() {}`、带类体的枚举常量，Kotlin `object : X {}`）的成员当成外层类的成员，又不知道匿名类实现了谁。Find Usages、行首的实现标记、Go to Implementation、Super Method、Type / Method Hierarchy、Change Signature 都受影响。

## 进度

### 2026-12-25

- 认领。
