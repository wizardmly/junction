---
id: ux-structure-member-types
title: Structure 工具窗口和 File Structure 弹窗显示成员的参数和返回类型
features: [File Structure（Ctrl+F12）, Structure 工具窗口（Alt+7，macOS ⌘7，2026-12-08）]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-structure-member-types
pr:
claimed: 2026-12-08
files: [src/index/presentation.rs, src/index/service.rs, src/ui/structure_view.rs, src/ui/workspace/navigation.rs]
---

## 要做什么

IntelliJ 的 Structure 工具窗口和 File Structure 弹窗把成员写成 `onCreate(Bundle?): Unit`、`isOffline: StateFlow<Boolean>`（Kotlin：`KotlinFirStructureElementPresentation` 的渲染器，去掉修饰符和关键字，参数只写类型，vararg 写在类型前，扩展函数的接收者写在名字前；Java：`get(int): String`、`count: int`）。现在两处只显示名字，File Structure 后面还跟一个灰色的种类（method、property），IntelliJ 没有。

## 进度
