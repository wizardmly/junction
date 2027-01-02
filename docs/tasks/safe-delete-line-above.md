---
id: safe-delete-line-above
title: Safe Delete 不能连上一行一起删（上一行的行尾注释被当成本声明的注释）
features: Safe Delete、Introduce Constant / Property、Create Property
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/safe-delete-line-above
pr:
claimed: 2027-01-02
files: src/index/symbols.rs, src/index/safe_delete.rs, src/index/introduce.rs, src/index/introduce_property.rs, src/index/create_variable.rs
---

## 要做什么

`private int a; // two` 下一行的字段做 Safe Delete 时，上一行整行一起被删（丢代码）。原因：把前一个兄弟注释节点当成本声明上方的注释，没检查它是否独占一行。Introduce Constant / Property、Create Property 有同样的写法。

## 进度
