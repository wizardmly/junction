---
id: java-switch-case-indent
title: Java switch 里 case 标签后回车要缩进一级
features: 编辑器打字缩进
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/java-switch-case-indent
pr:
claimed: 2026-12-27
files: vendor/gpui-base/src/input/base/state.rs, src/ui/file_editor.rs
---

## 要做什么

实测发现：Java 里 `case 1:` / `default:` 后按 Enter，新行和标签对齐；Android Studio 里多缩进一级
（IntelliJ `JavaLikeLangLineIndentProvider.isColonAfterLabelOrCase`）。在 `break;` 后输 `case 2:`，
敲到 `:` 时标签行要退回 case 的缩进（`JavaTypedHandlerBase.autoIndentCase`）。

## 进度
