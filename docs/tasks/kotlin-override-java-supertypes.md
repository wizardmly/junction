---
id: kotlin-override-java-supertypes
title: Override / Implement：父类型是另一种语言时签名要转换
features: 代码生成
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/kotlin-override-java-supertypes
pr:
claimed: 2026-12-27
files: src/index/overrides.rs, src/domain/overrides.rs, src/domain/java_in_kotlin.rs, src/domain/kotlin_in_java.rs
---

## 要做什么

Kotlin 类继承工程里的 Java 类或接口时，补全和 Override / Implement 对话框里只有 `Any` 的三个方法：父类型是按 Kotlin 语法读的，Java 成员全部解析失败（Android 里 `Activity.onCreate` 这类最常用）。反方向（Java 类实现 Kotlin 接口）会写出错误的签名。要按父类型自己的语言解析，再按 IntelliJ K2 的写法转成当前类的语言。

## 进度
