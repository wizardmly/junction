---
id: deprecated-replace-all
title: "ReplaceWith：整个项目替换和几种写法"
features: 编辑器
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/deprecated-replace-all
pr:
claimed: 2026-12-28
files: [src/index/replace_with.rs, src/ui/file_editor/fixes.rs]
---

## 要做什么

- `ReplaceWith`：整个项目里替换（“Replace usages of 'x' in whole project”）；实参会算两次时照 IntelliJ 先引入局部变量；`a?.old()` 配 `new(this)` 写成 `a?.let { new(it) }`；中缀调用和类型别名；保留用处里的注释。

## 进度
