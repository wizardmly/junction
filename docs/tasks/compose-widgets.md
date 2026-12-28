---
id: compose-widgets
title: Compose：Surround with widget、Remove wrapper 和实时模板
features: 编辑器
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/compose-widgets
pr: 830
claimed: 2026-12-27
files: src/index/compose.rs, src/domain/live_templates.rs, src/domain/modules.rs, src/ui/file_editor/fixes.rs
---

## 要做什么

照 Android Studio 的 compose-ide-plugin：

- Alt+Enter › Surround with widget（Surround with Container / Row / Column）；
- Alt+Enter › Remove wrapper（光标在 `Box` / `Row` / `Column` 上）；
- AndroidCompose 实时模板：`comp`、`paddp`、`weight`、`W`、`WR`、`WC`，只在开了 Compose 的文件里出现。

## 进度

- 2026-12-27：做完。`index/compose.rs`（`surround_range`、`remove_wrapper`、`compose_file`），`live_templates.rs` 的 `COMPOSE` 组（`find` / `completing` / `surrounding` 多一个 `compose` 参数），`ModuleGraph::uses_compose`，`Choice::SurroundWidgets` / `Widget`。Xvfb 实测三个动作。
  AS 源码在 JetBrains/android 的 `compose-ide-plugin`（公开仓库，`--filter=blob:none` 克隆即可读）。
  没做：`prev` 等预览模板、ComposeWrapModifiersAction、Create Preview；`android-templates/resources/liveTemplates/` 里的 `logd` / `toast` 等 Android 模板 Junction 也还没有。
