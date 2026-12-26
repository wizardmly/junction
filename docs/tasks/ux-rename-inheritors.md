---
id: ux-rename-inheritors
title: Rename inheritors 把同名类型的子类也列出来
features: 第 11 节
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-rename-inheritors
pr: 795
claimed: 2026-12-26
files: src/index/hierarchy.rs, src/index/service.rs, src/ui/workspace/files.rs
---

## 要做什么

重命名类时的 “Rename inheritors” 按简单名找子类，嵌套的同名接口（`Factory`、`Callback`）的子类也会被列出来一起改名。

## 进度

- 2026-12-26：做完。`hierarchy::inheritors` 多收声明所在的文件，经 `subtypes` 按声明走。同一个文件里有两个同名类型时取第一个。
