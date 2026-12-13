---
id: ux-enter-kotlin-cases
title: Enter 对照 IntelliJ 的 Kotlin enterHandler 用例补漏：光标后的空格不带到新行、lambda 的 `{ | }` / `{ x -> | }` 拆成三行
features: 编辑器 Enter
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-enter-kotlin-cases
pr:
claimed: 2026-12-13
files: vendor/gpui-base/src/input/base/state.rs, docs/FEATURES.md
---

## 要做什么

用 IntelliJ Kotlin `editor/enterHandler` 测试数据（见 ux-enter-split-string 的进度）里不一致的用例补漏：

- 在代码里按 Enter 时光标后面的空格不带到新行（IntelliJ 的 EnterHandler 会删掉），现在 `else| {` 回车后新行是 ` {`，多一个空格；
- Kotlin lambda 的 `{ | }`、`{ x ->|}`、`{ x -> | }` 回车时像 `{|}` 一样拆成三行（`KotlinEnterHandler`：`{` 或 `->` 后、`}` 前，中间只有空格）。

## 进度
