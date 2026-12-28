---
id: java-format-operators
title: Java 的 Reformat 补上位运算、移位、for 分号和类型转换后的空格
features: 编辑器代码分析
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/java-format-operators
pr:
claimed: 2026-12-28
files: src/domain/reformat.rs
---

## 要做什么

实测 Reformat Code：`for (int i = 0;i < 10;i++)`、`catch (Exception|Error e)`、`(Object)x`、`a&b`、`x<<2` 原样不动。IntelliJ 默认（`SPACE_AFTER_SEMICOLON`、`SPACE_AROUND_BITWISE_OPERATORS`、`SPACE_AROUND_SHIFT_OPERATORS`、`SPACE_AFTER_TYPE_CAST`）都加空格。

## 进度
