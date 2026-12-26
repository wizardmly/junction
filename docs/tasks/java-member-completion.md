---
id: java-member-completion
title: Java 类体里不补全写不进去的方法和字段
features: 代码补全
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/java-member-completion
claimed: 2026-12-26
pr: 789
files: src/index/java_syntax/keywords.rs、src/infra/index_code_model.rs、src/usecase/complete_code.rs
---

## 要做什么

Java 类体里开始写一个成员时（`c｜`、`private c｜`、匿名类体里），补全里还有本类和父类的方法、字段，选了写不成合法代码。IntelliJ 这里只给类型、关键字和生成的方法。

## 进度

### 2026-12-26

- `index::java_syntax::member_start`：类型体里或文件顶层、注解和修饰符之后；`CodeContext::declaration` 对 Java 也置位，`complete_code` 里 Java 这时只留类型和关键字（生成的方法在排序后追加，不受影响）。
- 枚举常量区、`@` 后面、`import` 不算。
