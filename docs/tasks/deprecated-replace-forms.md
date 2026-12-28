---
id: deprecated-replace-forms
title: "ReplaceWith：还不给修复的几种写法"
features: 编辑器
status: open
owner:
branch:
pr:
claimed:
files: [src/index/replace_with.rs]
---

## 要做什么

- 实参会算两次时照 IntelliJ 先引入局部变量。
- `a?.old()` 配 `new(this)` 写成 `a?.let { new(it) }`。
- 中缀调用和类型别名。
- 保留用处里的注释。

## 进度
