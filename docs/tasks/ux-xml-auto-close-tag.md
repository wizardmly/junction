---
id: ux-xml-auto-close-tag
title: XML 里输入 > 和 </ 自动补全结束标签
features: 括号配对高亮和 Move Caret to Matching Brace
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-xml-auto-close-tag
pr:
claimed: 2026-12-11
files:
  - src/index/xml_typed.rs
  - src/index/xml_brace.rs
  - src/ui/file_editor.rs
  - vendor/gpui-base/src/input/base/state.rs
  - vendor/gpui-component/src/input/mod.rs
---

## 要做什么

AS 里在 XML（布局、AndroidManifest 等）里输入 `<TextView` 再按 `>`，会自动补上 `</TextView>`，光标留在中间；输入 `</` 会补全成最近一个没关的标签的结束标签；在开始标签末尾输入 `/` 补上 `>` 成为 `/>`。Junction 以前什么都不补。照 IntelliJ 的 XmlGtTypedHandler / XmlSlashTypedHandler（Settings › Editor › General › Smart Keys › XML/HTML 的 “Automatically insert closing tag” 默认开）实现。

## 进度

