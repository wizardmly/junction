---
id: completion-callable-references
title: "`::` 后面的补全（`viewModel::refresh`、`Foo::class.java`）"
features: 编辑器 › 代码补全
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/completion-callable-references
pr: 752
claimed: 2026-12-24
files: src/usecase/complete_code.rs, src/domain/completion.rs, src/infra/index_code_model.rs, src/ui/completion.rs, src/index/nav.rs
---

## 要做什么

- Kotlin / Java 的 `x::name` 选中函数后多插入了 `()`，IntelliJ 只插入名字。
- Kotlin 的 `Foo::` 后面没有 `class`、`class.java`，也没有伴生对象的成员；函数类型参数的函数列了两次。
- `::name`（没有接收者）里列出了局部变量、参数和关键字，这些都不能引用。
- 输入 `::` 时 Kotlin 自动弹出（IntelliJ 的 `autoPopupColon`）。
- Java 的 `Foo::` 没有静态方法和 `new`，却列出了字段。

## 进度

### 2026-12-24

- 认领。
- `domain::completion::Reference`（`Value` / `Type` / `Array` / `Nothing`）说明 `::` 前面是什么，由 `nav::reference` 算出，放在 `CodeContext::reference`；`complete_code` 的 `literals`（`class`、`class.java`）、`is_referable`（哪些能引用），`Type` 时把实例成员和类成员合在一起；`Completions::reference` 让界面只插入名字。
- `ui/completion.rs`：Kotlin 的 `:` 也触发，只有一个冒号时立刻返回空；语言服务器给出的列表同样不加 `()`。
- `Flavor::is_abstract` 现在类也有。
- 核对：Now in Android 里 272 处 `::name` 只输第一个字母，247 处在前三个，15 处靠后，10 处补不出来，都用到了测试环境里没有的库；IntelliJ 源码 69 处 Java 引用，57 处在前三个，9 处靠后，3 处补不出来。不带 `::` 的 3333 处补全没有变化，耗时一样。
- 没做：按期望的函数类型排序（`onClick = viewModel::` 时先列参数对得上的）；`object` 也会出现在 `::` 后面；Java 不管类能不能实例化都列 `new`。
