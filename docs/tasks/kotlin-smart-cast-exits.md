---
id: kotlin-smart-cast-exits
title: Kotlin smart cast：`&&` 右边和 `if (x !is T) return` 之后
features: [代码索引与跳转, 代码补全]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/kotlin-smart-cast-exits
pr:
claimed: 2026-12-20
files: [src/index/nav.rs]
---

## 要做什么

接 kotlin-smart-cast（#709）剩下的：`x is T && x.ok` 的 `&&` 右边，和 `if (x !is T) return`（`throw` / `continue` / `break`）之后的代码，也按 `T` 解析 `x` 的成员。

## 进度

### 2026-12-20

- 认领。
