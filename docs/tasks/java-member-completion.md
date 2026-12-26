---
id: java-member-completion
title: Java 类体里不补全写不进去的方法和字段
features: 代码补全
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/java-member-completion
claimed: 2026-12-26
pr:
files: src/index/java_syntax/keywords.rs、src/infra/index_code_model.rs、src/usecase/complete_code.rs
---

## 要做什么

Java 类体里开始写一个成员时（`c｜`、`private c｜`、匿名类体里），补全里还有本类和父类的方法、字段，选了写不成合法代码。IntelliJ 这里只给类型、关键字和生成的方法。

## 进度
