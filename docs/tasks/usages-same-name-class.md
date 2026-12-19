---
id: usages-same-name-class
title: Find Usages / Rename 不把别的包里同名类的成员当成同一个符号
features: "Find Usages（Alt+F7）；Rename（Shift+F6）"
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/usages-same-name-class
pr:
claimed: 2026-12-19
files:
  - src/index/nav.rs
---

## 要做什么

#674 实测时看到：在 `a.Repo` 的 `fun load()` 上 Alt+F7，Declarations 组里还列出 `demo.data.Repo`（另一个包里同名的类）的 `fun load()`。`nav::SameSymbol::related` 只按类的简单名比较，两个包里都叫 `Repo` 就被当成同一个类（或上下级），它的成员、通过它解析到的用法都算成“我们的”，Rename 也会一起改。IntelliJ 按 PSI 解析，不同包的同名类是不同的类。

## 进度

### 2026-12-19

- 认领。
