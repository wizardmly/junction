---
id: reformat-chain-after-closers
title: Reformat Code 对齐 IntelliJ：lambda 收尾后的 .call 缩进、链式调用前的注释跟着调用缩进
features: "代码编辑器 › Reformat Code"
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/reformat-chain-after-closers
pr:
claimed: 2026-12-19
files:
  - src/domain/reformat.rs
---

## 要做什么

在 nowinandroid 里对已经格式化好的文件按 Ctrl+Alt+L，有两处被多改（IntelliJ / AS 不会动）：

1. ForYouViewModel.kt：`val x =` 换行后的 `combine(…) { … }` 收尾 `}` 后面的 `.stateIn(` 被缩回到和 `combine` 同一列（应该再深一级）。
2. SearchViewModel.kt：`getSearchContentsUseCase(query)` 和 `.map` 之间的 `//` 注释被往左挪了一级（应该和 `.map` 对齐）。

## 进度

### 2026-12-19

- 认领。
