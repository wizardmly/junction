---
id: kotlin-null-smart-cast
title: Kotlin 判空之后的变量按非空算（智能转换），Type Info 显示 smart cast from
features: [编辑器, Type Info, Extract Method]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/kotlin-null-smart-cast
pr: 728
claimed: 2026-12-23
files: [src/index/smart_cast.rs, src/index/kotlin_types.rs, src/index/extract_method.rs, src/ui/file_editor/type_info.rs]
---

## 要做什么

- `if (user != null) { … }`、`user ?: return`、`if (user == null) return` 之后，`index::kotlin_types` 仍把 `user` 当 `User?`：Extract Function 的参数写成 `User?`，后缀模板多列 `nn` / `null`、少列 `if` / `for`，Introduce Variable 写出的类型多一个 `?`。
- 按 Kotlin 的数据流规则算：条件（`&&` / `||` / `!`、`== null`、`is`、`isNullOrEmpty()`）、`when` 分支、提前退出、`!!`、`as T`、`requireNotNull` 等；只对稳定的值（`val`、参数、没被重新赋值的局部 `var`、同包里没有 getter / 委托 / open 的 `val` 属性）。
- Type Info 照 `KotlinHighLevelExpressionTypeProvider` 显示第二行 `smart cast from …`。

## 进度

### 2026-12-23

- 认领。
- `index::smart_cast`（新）：`at(tree, text, range, member)` 从使用处往上走语法树，收集 `Fact`（路径 `a.b`、非空 / 类型、在哪里之后成立），返回 `Cast { not_null, ty }`。条件在 `implied(condition, truth)`，语句之后成立的在 `after` / `evaluated`，`when` 在 `entered` / `matched`。
- 稳定性在 `stability`：参数和局部 `val` 可以；局部 `var` 只在判断和使用之间没赋值、不在循环里被改、没有 lambda 改它时可以；属性要求 `val`、没有 getter / 委托、不是 open / abstract、不在接口里。别的模块的属性不转换（`Infer::is_stable`，按 `/src/` 前面的路径和包名对应的目录判断是不是同一模块，判断不了就不转）。
- 接入点是 `Infer::full` 里的 `Infer::cast`，所以后缀模板、Introduce Variable、Go to Declaration、补全都受益；没写完、解析不出的代码仍用 `nav::smart_cast` 按文本判断。`smart_cast_at` 同时给出转换后和声明的类型，Type Info 和 Extract Function 用它。
- 坑：`locals::resolve` 不把 `it` 解析到声明，跨过 lambda 就停；字符串模板 `"$user"` 的节点带着 `$`。
- 测过：单元测试 7 组；nowinandroid 的 20708 个名字和成员逐个问一遍共 9.5 秒，最慢 37 毫秒，认出 30 处转换，和源码里的判断逐条对过；Linux Xvfb 实测 Type Info 两行、判空后 `.nn` 不再出现、Extract Function 参数是 `Topic`。
- 没做：Extract Function 里 `a.b` 被转换时整个提成参数；没写接收者的父类属性、文件顶层属性判空后不转换。
