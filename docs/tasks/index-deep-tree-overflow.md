---
id: index-deep-tree-overflow
title: 索引语法树嵌套很深的文件时栈溢出退出
features: [M7]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/index-deep-tree-overflow
pr:
claimed: 2026-12-31
files: src/index/symbols.rs
---

## 要做什么

打开依赖里有 `freetype-sys` 的 Rust 项目（如 Junction 自己），索引库时整个程序退出：`thread '<unknown>' has overflowed its stack`。`freetype2/src/psnames/pstables.h` 的大数组让语法树嵌套三千多层，`symbols::Walker::walk` 递归超过了索引线程的 2MB 栈。

## 进度
