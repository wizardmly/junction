---
id: java-reference-colors
title: "Java 里要查别的文件才知道的颜色"
features: 编辑器
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/java-reference-colors
pr:
claimed: 2026-12-25
files: [src/index/java_syntax/, src/index/java_reference_colors.rs, src/index/kotlin_reference_colors.rs, src/ui/file_editor/reference_colors.rs]
---

## 要做什么

docs/tasks/java-colors.md 只看当前文件。剩下的要用索引解析：

- 从别的文件里的父类继承来的字段（现在没有颜色）和静态方法（现在不是斜体）。
- `A::b` 里 `A` 在别的文件时，`b` 是不是静态方法。
- 按样子猜的：`Upper.call()`、`Upper.x`、`x.y`、`UPPER_CASE`，用索引确认。
- 重载：同名方法里有静态也有非静态时，按参数选。

和 docs/tasks/kotlin-reference-colors.md 用同一套后台计算，编辑后旧的颜色跟着文字移动，不能拖慢输入。

## 进度

### 2026-12-25

- 认领。
