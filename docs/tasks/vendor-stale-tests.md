---
id: vendor-stale-tests
title: 修好 vendor/gpui-base 里 8 个过时的单测
features: 编辑器内核测试
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/vendor-stale-tests
pr:
claimed: 2026-12-19
files:
  - vendor/gpui-base/src/input/base/state.rs
  - vendor/gpui-base/src/toast.rs
  - HANDOFF.md
---

## 要做什么

`vendor/gpui-base` 的单测（`cargo test --offline --lib`，不在 workspace 里，CI 不跑）在 master 上一直有 8 个失败，
之前的任务都写“和 master 一样”跳过。逐个查清是行为有 bug 还是测试过时：都是 Junction 照 IntelliJ 有意改了行为、测试没跟上，
改测试让它们测现在的行为，组件库测试恢复全绿。

## 进度

### 2026-12-19

- 认领。
