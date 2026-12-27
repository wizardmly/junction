---
id: compose-widgets
title: Compose：Surround with widget、Remove wrapper 和实时模板
features: 编辑器
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/compose-widgets
pr:
claimed: 2026-12-27
files: src/index/compose.rs, src/domain/live_templates.rs, src/domain/modules.rs, src/ui/file_editor/fixes.rs
---

## 要做什么

照 Android Studio 的 compose-ide-plugin：

- Alt+Enter › Surround with widget（Surround with Container / Row / Column）；
- Alt+Enter › Remove wrapper（光标在 `Box` / `Row` / `Column` 上）；
- AndroidCompose 实时模板：`comp`、`paddp`、`weight`、`W`、`WR`、`WC`，只在开了 Compose 的文件里出现。

## 进度
