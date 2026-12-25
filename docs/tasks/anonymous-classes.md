---
id: anonymous-classes
title: 匿名类里的实现跟着改名、出现在实现标记和 Go to Implementation 里
features: 代码导航（实现标记、Go to Implementation、Type Hierarchy）、重构（Rename）
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/anonymous-classes
pr: 771
claimed: 2026-12-25
files: src/index/anonymous.rs、src/index/symbols.rs、src/index/store.rs、src/index/hierarchy.rs、src/index/nav.rs
---

## 要做什么

给 Java 接口的方法改名时，别的文件里 `new Listener() { … }` 的实现没跟着改，会改坏代码。原因是索引把匿名类（Java `new X() {}`、带类体的枚举常量，Kotlin `object : X {}`）的成员当成外层类的成员，又不知道匿名类实现了谁。Find Usages、行首的实现标记、Go to Implementation、Super Method、Type / Method Hierarchy、Change Signature 都受影响。

## 进度

### 2026-12-25

- 认领。
- 新增 `src/index/anonymous.rs`：`Anonymous { class, members }`，`class` 是一个不进符号表的 `Symbol`（`detail = "anonymous"`，`supers` 是父类型，名字照 IntelliJ 的写法），`members` 是成员在本文件符号表里的下标。`symbols::declared` 一次解析同时给出符号和匿名类；`FileEntry.anonymous`、`ProjectIndex::anonymous_subtypes_of`、`FileEntry::anonymous_of`。缓存版本 20（库 22）。
- 成员的 `container` 仍是外层类（很多地方靠 `holding_member` 判断），要分清时用 `anonymous_of`。
- `hierarchy.rs`：`subtypes`、`members_of`、`marks_with`、`super_targets`、`subtype_tree`、`member_of_node` 算上匿名类；`inheritors`（Rename inheritors）不算。`nav::SameSymbol::{overrides, related}`：匿名类的成员和它父类型的同名成员是同一个，和外层类的不是。
- 选择列表和层级窗口的图标：`CLASS_ANONYMOUS`、`OBJECT_KOTLIN`。
- 坑：Kotlin 写在一行里、方法后没有换行的 `object : X { fun f() {} }`，语法解析成“调用 + lambda”，`anonymous::found` 按 `call_expression` 认出来。
- 测试：`anonymous::tests`（名字、成员、标记、层级、改名）；Go to Declaration（Java 33031、Kotlin 10143 处）和补全的基线逐条一致；窗口里看过标记、列表、两种层级、跨文件改名和撤销。
- 没做：把 lambda 列为函数式接口的实现（IntelliJ 的 `FunctionalExpressionSearch`）；库源码里的匿名类；从多个同名嵌套类里认出“从父类继承来的那个”（`new Listener()`，工程里有几个 `Listener` 时）；光标在匿名类里但不在成员里时 Ctrl+U 去它的父类型。
