---
id: internal-member-scope
title: Kotlin internal 声明的 Find Usages / Rename 范围按 Gradle 模块算
features: "Find Usages（Alt+F7）；Rename（Shift+F6）"
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/internal-member-scope
pr:
claimed: 2026-12-19
files:
  - src/index/service.rs
  - src/index/nav.rs
---

## 要做什么

private-member-scope 留下的：`internal` 的使用范围。IntelliJ 的 use scope：Kotlin `internal` 声明只在它的模块里能用（同一个 Gradle 模块的 main / test 源集都算）。现在 Find Usages 和 Rename 按名字在整个工程里找，别的模块里同名的 `internal` 声明的用法也会混进来，Rename 还会把它们一起改掉。

这次只做声明本身写了 `internal` 的；`protected`（子类）和 internal 类里的成员（有效可见性）另开任务。

## 进度

### 2026-12-19

- 认领。
