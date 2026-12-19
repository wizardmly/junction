---
id: custom-region-folding
title: //region 和 //<editor-fold> 注释区域可以折叠（IntelliJ 的 CustomFoldingBuilder）
features: "代码编辑器 › 折叠"
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/custom-region-folding
pr:
claimed: 2026-12-19
files:
  - vendor/gpui-base/src/input/editor/display_map/
  - vendor/gpui-base/src/input/base/state.rs
---

## 要做什么

IntelliJ / AS 里 `//region 名字` … `//endregion`、NetBeans 风格的 `//<editor-fold desc="名字">` … `//</editor-fold>` 注释之间的代码可以折叠，折起来显示区域的名字（`CustomFoldingBuilder`、`VisualStudioCustomFoldingProvider`、`NetBeansCustomFoldingProvider`）。#688 的 Surround With 能加这两种注释，但编辑器还不能折叠它们。

## 进度

### 2026-12-19

- 认领。
