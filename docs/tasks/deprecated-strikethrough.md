---
id: deprecated-strikethrough
title: "用到 @Deprecated 的名字标出来"
features: 编辑器
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/deprecated-strikethrough
pr:
claimed: 2026-12-25
files: [src/index/kotlin_reference_colors.rs, src/index/java_reference_colors.rs, src/ui/file_editor/reference_colors.rs]
---

## 要做什么

IntelliJ 给用到的 `@Deprecated` 声明画删除线（`DEPRECATED_ATTRIBUTES`，`forRemoval = true` 是 `MARKED_FOR_REMOVAL_ATTRIBUTES`，红色删除线），Kotlin 和 Java 都有；声明本身的名字也画。补全列表里也有（先查现在有没有）。

- 用 docs/tasks/kotlin-reference-colors.md 和 docs/tasks/java-reference-colors.md 的后台计算；要认准是哪个声明，重载里只有一个过时时不能猜。
- 提示的文字（“'x' is deprecated. message”）和 Kotlin `ReplaceWith` 的快速修复可以另开任务。
- 和 Kotlin / Java 编译器的过时警告核对。

## 进度

### 2026-12-25

- 认领。
