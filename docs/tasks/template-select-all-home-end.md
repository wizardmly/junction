---
id: template-select-all-home-end
title: 原地改名和 Live Template 里 Ctrl+A、Home、End 只管当前这一处
features: 29. Live Templates / 改名
status: open
owner:
branch:
pr:
claimed:
files: src/ui/file_editor/templates.rs
---

## 要做什么

原地改名（Shift+F6）或填 Live Template 时按 Ctrl+A，现在选中整个文件，接着打字会把文件内容全部替换掉。IntelliJ 只选中当前这一处（`SelectAllHandler`）；光标在当前这一处里时，Home / End（带 Shift 也一样）停在它的开头 / 结尾，已经在那儿再按才到行首 / 行尾（`TemplateLineStartEndHandler`）。

## 进度
