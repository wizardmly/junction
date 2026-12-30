---
id: create-function-from-usage
title: Kotlin 里对找不到的函数调用按 Alt+Enter 生成函数（Create function）
features: [M7]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/create-function-from-usage
pr: 885
claimed: 2026-12-30
files: [src/domain/create_function.rs, src/index/create_function.rs, src/ui/file_editor/fixes.rs]
---

## 要做什么

AS 里在找不到的 `foo(a, b)` 上 Alt+Enter 有 “Create function 'foo'”（以及成员函数、扩展函数版本），Junction 没有。照 Kotlin 插件 `createFromUsage` 的结果做 Kotlin 的函数生成：参数名、参数类型、返回类型从调用处推断。

## 进度

- 2026-12-30：做完 Kotlin 的 Create function / member function / extension function。分析在 `index::create_function::candidates`（tree-sitter 找调用节点，`kotlin_types::type_of` 推实参类型），命名和文本在 `domain::create_function`，弹窗在 `ui/file_editor/fixes.rs`（`Choice::CreateFunction`）。坑：目标在另一个文件时，列表出来之后那个文件可能被保存过（未保存的修改先保存），所以应用时用 `CreateFunction::placed_in` 按当前内容重新定位；tree-sitter 把 `object : X { … }` 解析成带 lambda 的调用。没做、以后可以单开任务：就地模板改名 / 类型、泛型参数、Java 类的成员、Create local variable / property / class from usage。
