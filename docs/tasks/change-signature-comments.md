---
id: change-signature-comments
title: "Change Signature 保留参数和实参旁的注释"
features: 重构
status: done
owner: "Claude（项目线程）/ 替 Megan 干活"
branch: task/change-signature-comments
pr: 936
claimed: 2027-01-01
files: [src/domain/keep_comments.rs, src/domain/change_signature.rs, src/domain/introduce_parameter.rs, src/index/change_signature.rs, src/index/introduce_parameter.rs]
---

## 要做什么

Change Signature 改写参数列表和调用处实参时，现在会把里面的 `//`、`/* */` 注释丢掉。注释要跟着它旁边的参数 / 实参走（IntelliJ 保留参数的注释）。

## 进度

- 2027-01-01：完成。`keep_comments::{Comments, of_items, join_items}`；`Param::comments`、`CallSite::{comments, indent, comments_for}`。
  - 没做：Inline Function 内联多语句函数体时仍会丢掉函数体里的注释。
