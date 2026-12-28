---
id: ux-ctrl-click
title: Ctrl+单击跳转 / 列出用处没反应
features: 第 11 节
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-ctrl-click
pr:
claimed: 2026-12-28
files: vendor/gpui-base/src/input/editor/lsp/{definitions,hover,mod}.rs, vendor/gpui-base/src/input/base/state.rs
---

## 要做什么

Ctrl+单击声明不弹 Usages、单击调用处不跳到声明。#763 把悬停弹窗和问题提示合并后，按着 Ctrl 时关弹窗会连带取消刚发起的定义查询（两者共用 `_hover_task`），下划线和单击都拿不到结果。

## 进度

### 2026-12-28

- 认领。
