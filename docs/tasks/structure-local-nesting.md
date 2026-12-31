---
id: structure-local-nesting
title: Structure / File Structure 里局部声明和匿名类成员的层级
features: [M7]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/structure-local-nesting
pr:
claimed: 2026-12-31
files: src/index/structure_members.rs, src/ui/structure_view.rs, src/ui/workspace/navigation.rs, src/index/service.rs
---

## 要做什么

函数体里的局部函数和 `object : …` 的方法、无名 `companion object` 的成员，现在都平铺成外层类（或文件）的成员。照 IntelliJ 的 Kotlin `getStructureViewChildren` 把它们放到函数 / 属性 / companion 节点下面；Java 照 `PsiMethodTreeElement` 只在方法下面显示局部类，不显示匿名类的成员。

## 进度
