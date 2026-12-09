---
id: ux-highlight-usages-keep-on-edit
title: 体验：Highlight Usages in File 的高亮在编辑后保留（照 IntelliJ）
features: "Highlight Usages in File"
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-highlight-usages-keep-on-edit
pr: 446
claimed: 2026-12-09
files:
  - src/ui/file_editor/caret_usages.rs
---

## 要做什么

IntelliJ 的 Highlight Usages in File（Ctrl+Shift+F7）用 `HighlightManager.addRangeHighlight(..., hideByTextChange = false, ...)` 加高亮：打字不会清掉，高亮随文本移动，只有 Esc 或在某处再按一次才清。Junction 一打字就清掉了。

另外 FEATURES 里记的“没做 N usages found 提示”：IntelliJ 是写到状态栏的 info 文字里，而新 UI 默认把导航栏放在状态栏，这时 `InfoAndProgressPanel` 不显示状态文字，所以 AS 里默认看不到这句提示，不算缺口。

## 进度
