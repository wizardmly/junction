---
id: type-parameter-nav
title: 泛型参数（T）能跳转、查找用处、改名、看文档和补全
features: "代码导航：Go to Declaration、Find Usages；重构：Rename；补全"
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/type-parameter-nav
pr:
claimed: 2026-12-25
files: src/index/type_parameters.rs（新）、src/index/locals.rs、src/index/service.rs、src/infra/index_code_model.rs
---

## 要做什么

`class Box<T>`、`fun <T> f()`、Java 的 `<T extends Foo> void m()` 里的 `T` 现在没有当成声明：
Ctrl+点跳不到它，和别处的类同名时（`class Task<Result>`）跳到那个类；Alt+F7、Shift+F6 按名字在整个项目里找。
照 IntelliJ 把它当成声明：跳转、查找用处、改名、光标处高亮、快速文档，以及在类型位置的补全里列出来。

## 进度

### 2026-12-25

- 认领。
