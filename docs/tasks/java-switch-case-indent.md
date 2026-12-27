---
id: java-switch-case-indent
title: Java switch 里 case 标签后回车要缩进一级
features: 编辑器打字缩进
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/java-switch-case-indent
pr: 813
claimed: 2026-12-27
files: vendor/gpui-base/src/input/base/state.rs, src/ui/file_editor.rs
---

## 要做什么

实测发现：Java 里 `case 1:` / `default:` 后按 Enter，新行和标签对齐；Android Studio 里多缩进一级
（IntelliJ `JavaLikeLangLineIndentProvider.isColonAfterLabelOrCase`）。在 `break;` 后输 `case 2:`，
敲到 `:` 时标签行要退回 case 的缩进（`JavaTypedHandlerBase.autoIndentCase`）。

## 进度

- 2026-12-27：做完。`InputState::java_switch_label`（判断 `case …:` / `default:` 行，`->` 规则不算）用在 Enter 和
  `proper_indent`；敲 `:` 时 `reindent_typed_line` 用 `java_case_indent` 按最内层没关的 `switch` 重新缩进标签行，
  `set_indent_case` 接 Code Style。vendor/gpui-base 不在 workspace 里，单测跑不了，靠窗口实测：在运行的程序里
  依次敲带 `case`、`case 3: {`、`default` 的 switch，保存的文件缩进和 AS 一致。
