---
id: change-signature-paren
title: Change Signature 多行参数列表保持 ( ) 原来的位置
features: Change Signature
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/change-signature-paren
pr: 944
claimed: 2027-01-02
files: src/domain/change_signature.rs
---

## 要做什么

参数列表换行但 `(a,` / `b)` 和参数同一行时，Change Signature 之后第一个参数被挪到下一行、`)` 掉到第 0 列。应保持原来的排法。

## 进度

- 2027-01-02：`domain::change_signature::parameter_list` 多一个参数 `own_indent`；第一个参数原来跟在 `(` 后、`)` 原来跟在最后一个参数后的，改完照旧，最后一个参数带 `//` 时 `)` 另起一行用声明的缩进。走查 Inline Method、Introduce Parameter 正常。Linux Xvfb 实测。
