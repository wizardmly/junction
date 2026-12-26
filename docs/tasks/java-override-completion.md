---
id: java-override-completion
title: Java 类体里补全重写方法和 getter / setter
features: 代码补全
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/java-override-completion
claimed: 2026-12-26
files: src/index/overrides.rs、src/infra/index_code_model.rs、src/usecase/complete_code.rs、src/domain/overrides.rs、src/index/generate.rs
---

## 要做什么

Java 类体里打 `onCre`，Android Studio 给 `public void onCreate(Bundle savedInstanceState) {...}`，打字段名相关的字母还给 getter / setter，选中写出整个方法；Junction 现在什么也不给。照 IntelliJ 的 `JavaGenerateMemberCompletionContributor`。

## 进度
