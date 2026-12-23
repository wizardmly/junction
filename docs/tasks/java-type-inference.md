---
id: java-type-inference
title: Java 文件里的类型推断：Ctrl+B、补全、Type Info、参数信息
features: [Go to Declaration, 代码补全, Type Info, Parameter Info]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/java-type-inference
pr:
claimed: 2026-12-23
files: [src/index/java_types.rs, src/index/nav.rs, src/index/overloads.rs, src/index/type_info.rs, src/infra/index_code_model.rs, src/ui/file_editor/parameter_info.rs]
---

## 要做什么

- Java 里 `x.load().` 后面是什么类型，以前只看声明那一行猜：链式调用、泛型、lambda 参数、`var` 都推不出来，Ctrl+B 就把全项目同名的成员都列出来，补全也列不出成员。
- 按语法树和索引推断 Java 表达式的类型，给 Ctrl+B、补全、后缀模板、Type Info、Extract Variable、参数信息用。

## 进度

### 2026-12-23

- 认领。
