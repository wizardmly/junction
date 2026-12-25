---
id: type-parameter-nav
title: 泛型参数（T）能跳转、查找用处、改名、看文档和补全
features: "代码导航：Go to Declaration、Find Usages；重构：Rename；补全"
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/type-parameter-nav
pr: 764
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
- 新模块 `src/index/type_parameters.rs`：`resolve` 从光标处的类型名往外找最近一个声明它的 `type_parameters`，返回和局部变量一样的 `Local`（加了 `type_parameter: true`）；`locals::resolve` 先问它，所以跳转、查找用处、改名、光标处高亮、`SameSymbol::other_at`（类改名时排除同名泛型参数）都接上了。`scopes` 是共用的往外走的规则。
- 坑：tree-sitter 把换行写的 getter / setter 放成属性的兄弟节点；代码没写完时类会散在 ERROR 里，这时只认前面最后一个 `<…>`。
- Java 静态成员里写外层类的 `T` 是编译错误，但名字仍指向它（javac、IntelliJ 都这样），所以跳转认、补全不列。
- 快速文档：`type_parameters::shown`，注释取 `quick_doc::parameter_doc`（Java 的名字带尖括号）。
- 补全：`IndexCodeModel::locals` 加上 `type_parameters::visible`，和局部变量共用一次解析，耗时没变。
- 核对：3.3 万处 Java、1 万处 Kotlin 的跳转结果和以前完全一致，补全抽样结果一致。Linux 真实窗口里看过两种语言。
- 没做：文档注释里的 `@param T`、`[T]` 不算用处，改名不跟着改；普通参数也一样，新建了 param-doc-references。
