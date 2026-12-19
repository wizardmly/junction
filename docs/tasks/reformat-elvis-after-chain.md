---
id: reformat-elvis-after-chain
title: Reformat Code 的 ?: 续行对齐 IntelliJ：跟在 .call 后面不多缩，跟在括号收尾后接着表达式开头缩进
features: "代码编辑器 › Reformat Code"
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/reformat-elvis-after-chain
pr:
claimed: 2026-12-19
files:
  - src/domain/reformat.rs
---

## 要做什么

接着 [reformat-chain-after-closers](reformat-chain-after-closers.md) 剩下的差异。nowinandroid 的 Jacoco.kt 里 `this` / `?.all` / `?.map { … }` / `?: provider { … }`，Ctrl+Alt+L 把 `?:` 比 `?.map` 多缩了一级；IntelliJ 的测试数据 `CallChainWrappingInElvis`（`.max()` 下一行 `?: -1` 同一缩进）和 `ElvisIndent`（`) as T?` 下一行的 `?:` 比开头的调用深一级）也都不对。

## 进度

### 2026-12-19

- 认领。
