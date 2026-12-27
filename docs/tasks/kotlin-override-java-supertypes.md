---
id: kotlin-override-java-supertypes
title: Override / Implement：父类型是另一种语言时签名要转换
features: 代码生成
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/kotlin-override-java-supertypes
pr: 826
claimed: 2026-12-27
files: src/index/overrides.rs, src/domain/overrides.rs, src/domain/java_in_kotlin.rs, src/domain/kotlin_in_java.rs
---

## 要做什么

Kotlin 类继承工程里的 Java 类或接口时，补全和 Override / Implement 对话框里只有 `Any` 的三个方法：父类型是按 Kotlin 语法读的，Java 成员全部解析失败（Android 里 `Activity.onCreate` 这类最常用）。反方向（Java 类实现 Kotlin 接口）会写出错误的签名。要按父类型自己的语言解析，再按 IntelliJ K2 的写法转成当前类的语言。

## 进度

- 2026-12-27：做完。`index::overrides::super_members` 按 `entry.lang` 解析每个父类型，语言不同时用 `java_in_kotlin::override_member` / `kotlin_in_java::override_members` 转换，类型实参也按当前类的语言写；`ov::signature_key` / `ov::overrides` 比较时不看可空性。测试 `kotlin_overrides_java_members`（IntelliJ `overrideImplement` 的 Java 用例）和 `java_overrides_kotlin_members`；Xvfb 实测 `class Home : Screen.Listener` 的 `override` 补全和 `class Other : Screen()` 的 Ctrl+O。
- 没做：Java 重写 Kotlin 时的 `@NotNull` / `@Nullable`、`suspend` 函数；Java 原始类型补 `<*>`。
