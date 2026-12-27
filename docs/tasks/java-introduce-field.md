---
id: java-introduce-field
title: Java 的 Introduce Field（Ctrl+Alt+F），提取方法认不带分号的整句
features: 重构
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/java-introduce-field
pr:
claimed: 2026-12-27
files: src/index/introduce.rs, src/domain/introduce_variable.rs, src/ui/file_editor.rs, src/ui/file_editor/in_place.rs, src/index/extract_method.rs
---

## 要做什么

实测发现：
- Java 文件里 Ctrl+Alt+F 没有反应：没有 Introduce Field。照 IntelliJ 的
  `IntroduceFieldHandler`：默认在当前方法里初始化（`private int i;` + `i = 表达式;`），静态方法里加 `static`。
- 选中 `sum += v * 2 + 1`（不带分号）按 Ctrl+Alt+M 提示选区不合法；IntelliJ 按整条语句提取。

## 进度
