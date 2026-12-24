---
id: java-void-call-semicolon
title: Java 的 void 方法补全后自动加分号
features: 编辑器 › 代码补全
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/java-void-call-semicolon
pr:
claimed: 2026-12-24
files: src/index/java_semicolon.rs, src/ui/completion.rs
---

## 要做什么

- IntelliJ 里 Java 的 void 方法补全后自动加 `;`（`JavaFrontendCompletionUtil.insertTail`）：`refresh();｜`、有参数时 `setTitle(｜);`，后面已经有 `;` 就跳过去；Junction 只插入 `refresh()`。
- 不加的地方：后面是 `.`、作实参的 lambda 的表达式体、`for` 的更新部分、方法引用。

## 进度

### 2026-12-24

- 认领。
