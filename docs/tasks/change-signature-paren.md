---
id: change-signature-paren
title: Change Signature 多行参数列表保持 ( ) 原来的位置
features: Change Signature
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/change-signature-paren
pr:
claimed: 2027-01-02
files: src/domain/change_signature.rs
---

## 要做什么

参数列表换行但 `(a,` / `b)` 和参数同一行时，Change Signature 之后第一个参数被挪到下一行、`)` 掉到第 0 列。应保持原来的排法。

## 进度
