---
id: java-format-operators
title: Java 的 Reformat 补上位运算、移位、for 分号和类型转换后的空格
features: 编辑器代码分析
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/java-format-operators
pr: 834
claimed: 2026-12-28
files: src/domain/reformat.rs
---

## 要做什么

实测 Reformat Code：`for (int i = 0;i < 10;i++)`、`catch (Exception|Error e)`、`(Object)x`、`a&b`、`x<<2` 原样不动。IntelliJ 默认（`SPACE_AFTER_SEMICOLON`、`SPACE_AROUND_BITWISE_OPERATORS`、`SPACE_AROUND_SHIFT_OPERATORS`、`SPACE_AFTER_TYPE_CAST`）都加空格。

## 进度

- 2026-12-28：完成。`domain/reformat.rs` 的 `normalize` 加了 Java 的位运算、移位（`angle_depth` 区分泛型的 `>>`）、`for` 头分号（`in_for_header`）、`assert` 冒号；`java_within` 在类型转换的 `)` 后补空格，`paren_kind` 把关键字后的括号当作转换或分组。用 IntelliJ `platform/util` 的 265 个 Java 文件核对过改动的行。
- 没做：这几项在 Settings › Code Style › Java › Spaces 里的开关。
