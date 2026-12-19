---
id: internal-class-members
title: internal 类 / 对象里成员的 Find Usages / Rename 范围按模块算（有效可见性）
features: "Find Usages（Alt+F7）；Rename（Shift+F6）"
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/internal-class-members
pr:
claimed: 2026-12-19
files:
  - src/index/service.rs
  - src/index/nav.rs
---

## 要做什么

接着 internal-member-scope（#673）：那次只看声明本身有没有写 `internal`。IntelliJ 的 use scope 按有效可见性算：`internal class Repo { fun load() }` 里的 `load` 虽然没写修饰符，外面的类是 internal，所以也只能在本模块里用。现在这种成员的 Find Usages / Rename 还会把别的模块里同名成员的用法算进来。

## 进度

### 2026-12-19

- 认领。
