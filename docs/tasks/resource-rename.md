---
id: resource-rename
title: 重命名值资源时连声明和 XML 引用一起改
features: [M7]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/resource-rename
pr: 865
claimed: 2026-12-29
files: src/index/resource_rename.rs, src/index/service.rs, docs/FEATURES.md
---

## 要做什么

在 `R.string.x` 上 Shift+F6 只改了代码，`strings.xml` 里的声明没改，结果编译失败。values 里声明的资源（string、color、dimen 等）要像 Android Studio 一样改声明（所有语言目录）、代码和 XML 引用；做不到的资源类型要拒绝，不能只改一半。

## 进度

2026-12-29：完成。

- `index::resource_rename::target` 在 `rename_target` 开头接管资源名；声明列是字符列，`Occurrence` 要 UTF-16 列。
- 引用按 `usage_pattern` 搜全项目，名字在匹配末尾。
- 剩下：id（含 ViewBinding 的驼峰名）、style、attr、文件资源的重命名（要改文件名）。
