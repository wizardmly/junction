---
id: ux-search-rank-contiguous
title: Search Everywhere 打分：连续匹配优先（AppState 先列 NiaAppState）
features: [Search Everywhere（双击 Shift）]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-search-rank-contiguous
pr: 370
claimed: 2026-12-05
files: [src/index/nav.rs]
---

## 要做什么

nowinandroid 里 Ctrl+N 搜 `AppState`，NiaAppStateTest 排在 NiaAppState 前面。原因在 `nav::combine` 的打分：连续匹配的字符每个 6 分，词首 10 分；`NiaAppStateTest` 可以在 `Sta` 之后放弃连续的 `te`，把 `t` 配到 `Test` 的 `T` 上多拿词首分（55 分），超过了一路连续匹配的 `NiaAppState`（52 分）。IntelliJ 的 MinusculeMatcher 优先连续的片段，会先列 NiaAppState。

## 进度

- 2026-12-05：`combine` 的 `walk` 里，非连续的匹配如果上一个匹配的下一个字符本来就能接着匹配（`broke_run`），只给 2 分，不给词首的 10 分。按词首缩写的查询（`NAS`）不受影响，因为那里没有可以接着连续匹配的字符。测试加在 `intellij_matching`（`AppState`、`State` 先 NiaAppState，`NAS` 仍然 NiaAppState 在 NavigationState 前）。nowinandroid 实测 `AppState` / `NAS` 的顺序都对。
