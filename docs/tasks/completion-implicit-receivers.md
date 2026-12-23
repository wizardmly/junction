---
id: completion-implicit-receivers
title: 补全列出继承来的成员和 lambda 接收者的成员
features: [代码补全]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/completion-implicit-receivers
pr:
claimed: 2026-12-23
files: [src/index/implicit_receivers.rs, src/index/kotlin_types.rs, src/index/nav.rs, src/index/overloads.rs, src/infra/index_code_model.rs, src/usecase/complete_code.rs, src/domain/completion.rs]
---

## 要做什么

- 不带 `x.` 直接输入时，只列本文件的成员和顶层声明：父类（写在别的文件或库里）的成员不在补全里，`flow { }`、`buildString { }`、`LazyColumn { }`、`with(x) { }` 里接收者的成员也不在。IntelliJ 都列。
- 推出代码所在位置的所有隐式接收者（由内到外：lambda 的接收者、扩展函数的接收者、匿名对象、所在的类），补全列出它们的成员和适用的扩展；Go to Declaration 和类型推断用同一份。
- Java 同样列继承来的成员。

## 进度

### 2026-12-23

- 认领。
