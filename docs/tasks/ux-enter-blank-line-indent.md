---
id: ux-enter-blank-line-indent
title: 空行上按 Enter 时新行缩进到所在位置
features: 编辑器 / Enter 缩进
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-enter-blank-line-indent
pr:
claimed: 2026-12-19
files:
  - vendor/gpui-base/src/input/base/state.rs
---

## 要做什么

在类成员之间的空行上按 Enter，新行的缩进照抄空行（0 格），光标停在第 0 列；IntelliJ 的 EnterHandler 问格式化器，
新行缩进到它所在的位置（类成员之间缩进一级）。在 nowinandroid 的 ForYouViewModel.kt 第 89 行试出来的。

## 进度

### 2026-12-19

- 认领。
