---
id: structure-local-nesting
title: Structure / File Structure 里局部声明和匿名类成员的层级
features: [M7]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/structure-local-nesting
pr: 895
claimed: 2026-12-31
files: src/index/structure_members.rs, src/ui/structure_view.rs, src/ui/workspace/navigation.rs, src/index/service.rs
---

## 要做什么

函数体里的局部函数和 `object : …` 的方法、无名 `companion object` 的成员，现在都平铺成外层类（或文件）的成员。照 IntelliJ 的 Kotlin `getStructureViewChildren` 把它们放到函数 / 属性 / companion 节点下面；Java 照 `PsiMethodTreeElement` 只在方法下面显示局部类，不显示匿名类的成员。

## 进度

- 2026-12-31：新模块 `src/index/structure_members.rs`（`members()` 返回带父节点下标的列表），`CodeIndex::structure_members` 供 Structure 工具窗口和 Ctrl+F12 共用，替换掉按 `container` 深度缩进的 `file_symbols`（已删）。匿名类用索引里的 `Anonymous.members`（Kotlin 名字以 `object in ` 开头的合成 `object : …` 节点），无名 companion 解析语法树找；局部声明按所在函数 / 属性的行范围归属。索引本身的 `container` 没改，跳转和补全不受影响。Linux Xvfb 实测（Jetchat 的 Conversation.kt）；Windows 需真机验证。
- 剩下：`init` 块在 IntelliJ 里也是节点，这里没有；默认展开层数仍是全部展开。
