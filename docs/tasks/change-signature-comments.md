---
id: change-signature-comments
title: "Change Signature 保留参数和实参旁的注释"
features: 重构
status: claimed
owner: "Claude（项目线程）/ 替 Megan 干活"
branch: task/change-signature-comments
pr:
claimed: 2027-01-01
files: [src/domain/keep_comments.rs, src/domain/change_signature.rs, src/domain/introduce_parameter.rs, src/index/change_signature.rs, src/index/introduce_parameter.rs]
---

## 要做什么

Change Signature 改写参数列表和调用处实参时，现在会把里面的 `//`、`/* */` 注释丢掉。注释要跟着它旁边的参数 / 实参走（IntelliJ 保留参数的注释）。

## 进度
