---
id: deprecated-more
title: "过时声明的其余部分：重写、ReplaceWith、结构窗口"
features: 编辑器
status: open
owner:
branch:
pr:
claimed:
files: [src/index/deprecated_uses.rs, src/ui/file_editor/fixes.rs]
---

## 要做什么

docs/tasks/deprecated-strikethrough.md 标出了用到过时声明的地方，剩下：

- 重写了过时的方法：Java “Overrides deprecated method in 'X'”，Kotlin 编译器的 `OVERRIDE_DEPRECATION`。
- Kotlin `ReplaceWith` 的快速修复（“Replace with 'area()'”，`DeprecatedSymbolUsageFix`），也可以在整个项目里替换。
- 结构窗口、Go to Class 等列表里过时的名字画删除线（先查现在有没有）。

## 进度
