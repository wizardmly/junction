---
id: ux-xml-continuation-indent
title: XML 开始标签里换行写属性时用 Code Style 的 Continuation indent
features: 编辑器 › XML / HTML 按标签层级缩进
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-xml-continuation-indent
pr:
claimed: 2026-12-12
files: vendor/gpui-base/src/input/editor/language_config.rs, vendor/gpui-base/src/input/base/state.rs, src/domain/code_style.rs, src/ui/file_editor.rs
---

## 要做什么

XML 开始标签的属性分多行写时，在 `<LinearLayout` 或属性行后按 Enter，新行比标签那行多缩进的量现在是一级缩进，
没读 Settings › Editor › Code Style › XML 的 Continuation indent。IntelliJ 的 XML 格式化器给属性的是续行缩进；
默认 4 时看不出差别，用户改成 8 时 Junction 还是缩 4。

## 进度
