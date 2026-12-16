---
id: perf-syntax-context-tree
title: 智能输入判断字符串 / 注释时复用高亮器的语法树，大文件不再每键全量重解析
features: 49. 编辑器基础操作
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/perf-syntax-context-tree
pr:
claimed: 2026-12-16
files: vendor/gpui-component/src/input/syntax_context.rs, vendor/gpui-component/src/highlighter/, vendor/gpui-base/src/input/base/mode.rs, vendor/gpui-base/src/input/editor/highlighting.rs
---

## 要做什么

配对引号 / 括号、跳过右括号、Enter 缩进等智能输入要问“光标在代码、字符串还是注释里”。现在回答它的
`TreeSitterSyntaxContext` 自己另存一棵树，文本一变就不带 InputEdit 从头全量解析，预算 5ms：

- 每敲一个键都要在 UI 线程上全量解析一遍整份文件；
- 文件大到 5ms 解析不完（几千行起）时直接放弃，所有位置都当成“代码”，于是在注释、字符串里打引号、括号也会被配对，
  和 IntelliJ 不一样。

高亮器每次编辑后已经用 InputEdit 增量解析了同一份文本。改成优先用高亮器那棵与当前文本一致的树回答，
树还没跟上（超大文件走后台解析）时在已编辑的旧树上做一次有预算的增量解析，再不行才回退到原来的路径。

## 进度
