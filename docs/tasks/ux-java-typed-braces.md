---
id: ux-java-typed-braces
title: Java 方法体里输入 { 照 IntelliJ 不自动补 }（Enter 时再补），switch 的 case -> 规则加 { 时把后面的语句包进去
features: "49. 编辑器基础操作"
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-java-typed-braces
pr:
claimed: 2026-12-16
files:
  - vendor/gpui-base/src/input/base/state.rs
  - docs/FEATURES.md
---

## 要做什么

照 IntelliJ 的 `JavaTypedHandlerBase.beforeCharTyped`（`c == '{'` 分支）和 `JavaTypingTest`：

- 方法体等代码块里输入 `{` 只插入 `{`，不补 `}`（IntelliJ 的注释：“manually wrapping part of method's code in 'if', 'while', etc”），按 Enter 时再由 “Insert pair '}'” 补上；lambda 的 `-> {`、匿名类 `new X() {`、局部类 / record、数组初始化 `= {`、类体里照常补 `}`；
- `case X -> ` 后面已经有语句时输入 `{`，把这条规则后面的表达式 / throw 语句包进 `{ … }`（`processOpenBraceInOneLineCaseRule`）。

## 进度
