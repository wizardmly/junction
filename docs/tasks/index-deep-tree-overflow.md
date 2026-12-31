---
id: index-deep-tree-overflow
title: 索引语法树嵌套很深的文件时栈溢出退出
features: [M7]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/index-deep-tree-overflow
pr: 901
claimed: 2026-12-31
files: src/index/symbols.rs
---

## 要做什么

打开依赖里有 `freetype-sys` 的 Rust 项目（如 Junction 自己），索引库时整个程序退出：`thread '<unknown>' has overflowed its stack`。`freetype2/src/psnames/pstables.h` 的大数组让语法树嵌套三千多层，`symbols::Walker::walk` 递归超过了索引线程的 2MB 栈。

## 进度

- 2026-12-31：`symbols::Walker` 加 `depth`，超过 `MAX_DEPTH` = 1000 不再往下走（这么深的地方没有有用的声明）。回归测试用 2 万项连加。Linux Xvfb 实测打开 Junction 自己（786 个库）和 `pstables.h`；Windows 上 `std::thread` 默认也是 2MB 栈，同样受益，需真机验证。其他递归遍历语法树的地方在索引路径上没有再触发。
