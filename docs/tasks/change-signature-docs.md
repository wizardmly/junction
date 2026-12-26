---
id: change-signature-docs
title: Change Signature 改参数时一起改文档注释
features: FEATURES.md 第 48 节
status: done
owner: "Claude（项目线程）/ 替 Megan 干活"
branch: task/change-signature-docs
claimed: 2026-12-26
pr: 804
files: src/domain/change_signature.rs, src/index/change_signature.rs
---

## 要做什么

Change Signature 改了参数名，KDoc 的 `[name]` / `@param name` 和 Javadoc 的
`@param name` 还是旧名字。照 IntelliJ：Kotlin 改名时一起改 KDoc 里的引用；Java 按新的
参数列表重排 `@param`（改名保留说明，删掉的去掉，新增的补一行），返回类型改成
`void` 时删 `@return`、从 `void` 改过来时补一行
（`CommonJavaRefactoringUtil.fixJavadocsForParams`）。

## 进度

2026-12-26：`Signature::doc` 是声明前的 `/** … */`，`Param::docs` 是 Kotlin 文档注释里
指向这个参数的名字（`doc_references::uses_of_local`）。`domain::change_signature::javadoc`
照 `fixJavadocsForParams` 重写 `@param` / `@return`。闭合的 `*/` 不单独成行的注释保持
原样。单元测试加窗口实测（Java 改名加交换顺序）。
