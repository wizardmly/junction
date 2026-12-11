---
id: ux-indent-status-popup
title: 状态栏缩进组件的弹出菜单（Indents Detection）
features: docs/FEATURES.md 第 49 节
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-indent-status-popup
pr: 503
claimed: 2026-12-11
files: src/ui/status_bar.rs, src/ui/file_editor.rs, src/domain/code_style.rs, docs/FEATURES.md
---

## 要做什么

照 IntelliJ 的 `CodeStyleStatusBarWidget` / `DetectableIndentOptionsProvider.MyUIContributor`：状态栏的 “4 spaces” 点开弹出菜单。缩进是检测出来的（和设置不同）时标题 “Indents Detection”，有 “Indent New Lines with 4 Spaces”（这个文件不用检测结果）、“Reindent File with 4 Spaces”；放弃过检测结果时有 “Indent New Lines with 2 spaces  detected” 恢复；都有 “Configure Indents for Kotlin…”；检测在用时有 “Disable Indents Detection”，关着时有 “Enable Indents Detection”。没检测出不同时标题 “Kotlin Code Style”。悬停提示 “Indent: 2 spaces  Detected”。

## 进度

- 2026-12-11：做完。
  - `domain::code_style`：`editing_indent` 拆成 `configured_indent`（`.editorconfig` 或设置 / 默认）和 `detected_indent`（只在检测结果和设置不同时返回，同 IntelliJ 的 `isDetected`）；`EditingIndent::title()`（“4 Spaces”）、`unit()`；`reindent(text, from, to)` 按级换算每行缩进，余下的列（对齐、注释的 ` *`）保留成空格。
  - `FileEditor`：`TextFormat::indent_source`（`IndentSource { used, configured, detected, rejected, detection_on }`），`apply_indent` 填它；`reject_detected_indent(reindent)`（Indent New Lines with… / Reindent File with…，只替换变了的那几行，一步撤销）、`restore_detected_indent`、`language_display_name`。关掉检测时清掉放弃的结果（同 `myDiscardedOptions.clear()`）。
  - `status_bar::indent_widget` / `indent_menu`：`Button` + `dropdown_menu_with_anchor(BottomRight)`，菜单项和顺序照 `CodeStyleStatusBarWidget.getActions` + `MyUIContributor.getActions` + `getActivatingAction`。
  - 测试：全量 991 个通过；`code_style` 单测 `detected_only_when_it_differs_and_reindents`；release 构建 11 个警告；Linux Xvfb 实测：2 格的 Two.kt 悬停 “Indent: 2 spaces  Detected”，菜单标题 Indents Detection 和四项；Reindent File with 4 Spaces 后文件变 4 格、状态栏 “4 spaces”，再开菜单是 “Indent New Lines with 2 spaces  detected”；Ctrl+Z 一步撤回。
  - 和 IntelliJ 的差别：Reindent 不走格式化器；“detected” 不是灰字；放弃的结果只记在这个标签页上。
