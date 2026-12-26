---
id: ux-supers-lookup
title: Go to Super / 实现查找在常见 Kotlin 写法上找不到
features: 第 11 节
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-supers-lookup
pr: 790
claimed: 2026-12-26
files: src/index/hierarchy.rs, src/index/symbols.rs, src/domain/imports.rs, src/index/usage_types.rs
---

## 要做什么

在 Signal-Android 上抽查 8000 多处“跳到父方法”，593 处找不到。

## 进度

- 2026-12-26：做完。① `symbols::delegations_before_bodies`：后面跟着类体的 `by 表达式` 解析前抹成空格（`usage_types` 里按文本认回 “Delegate”），`CACHE_VERSION` 22。② `marks_with`：走过的父类型按“名字 + 实际指向的声明”记，成员所在类按行号范围取而不是按名字。③ `Scopes::resolve` 限定名优先于本文件同名类；`imports::qualifiers` 读完整个类头。抽查脚本注意：按名字递归查父类型要记 visited，否则 `Factory` 这类名字会指数爆炸。没做：Type / Method Hierarchy 仍按简单名走父类型。
