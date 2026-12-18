---
id: nav-unsaved-text
title: 编辑过没保存的文件里跳转到正确的行
features: [M9]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/nav-unsaved-text
pr:
claimed: 2026-12-18
files: [src/index/store.rs, src/index/service.rs]
---

## 要做什么

索引只在保存文件时更新，文件改过还没保存时，Go to Declaration（Ctrl+B）、Quick Definition（Ctrl+Shift+I）、
Find Usages 等按索引里旧的行号跳。Xvfb 实测：在 `fun get()` 下面加一行 `none(1)`，不保存，Ctrl+B 跳到了 `fun reset()`。
IntelliJ 的 PSI 跟着文档走，没保存的改动也算。

## 进度
