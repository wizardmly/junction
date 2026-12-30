---
id: deprecated-replace-forms
title: "ReplaceWith：还不给修复的几种写法"
features: 编辑器
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/deprecated-replace-forms
pr:
claimed: 2026-12-30
files: [src/index/replace_with.rs]
---

## 要做什么

- 实参会算两次时照 IntelliJ 先引入局部变量。
- `a?.old()` 配 `new(this)` 写成 `a?.let { new(it) }`。
- 中缀调用和类型别名。
- 保留用处里的注释。

这次只做前两项（引入局部变量、`?.let`），中缀调用 / 类型别名和注释另拆任务。

## 进度
