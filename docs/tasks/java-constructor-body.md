---
id: java-constructor-body
title: Java 构造函数体里的编辑操作
features: [编辑器]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/java-constructor-body
pr:
claimed: 2026-12-27
files: [src/index/selection.rs, src/index/unwrap.rs]
---

## 要做什么

tree-sitter-java 里构造函数体是 `constructor_body`，不是 `block`。只认 `block` 的编辑操作在构造函数里行为和方法里不一样（提取变量、Surround With 已在 java-postfix-field-iop 修过）。

## 进度
