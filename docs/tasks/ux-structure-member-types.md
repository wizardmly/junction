---
id: ux-structure-member-types
title: Structure 工具窗口和 File Structure 弹窗显示成员的参数和返回类型
features: [File Structure（Ctrl+F12）, Structure 工具窗口（Alt+7，macOS ⌘7，2026-12-08）]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-structure-member-types
pr: 425
claimed: 2026-12-08
files: [src/index/presentation.rs, src/index/service.rs, src/ui/structure_view.rs, src/ui/workspace/navigation.rs]
---

## 要做什么

IntelliJ 的 Structure 工具窗口和 File Structure 弹窗把成员写成 `onCreate(Bundle?): Unit`、`isOffline: StateFlow<Boolean>`（Kotlin：`KotlinFirStructureElementPresentation` 的渲染器，去掉修饰符和关键字，参数只写类型，vararg 写在类型前，扩展函数的接收者写在名字前；Java：`get(int): String`、`count: int`）。现在两处只显示名字，File Structure 后面还跟一个灰色的种类（method、property），IntelliJ 没有。

## 进度

- 2026-12-08：新加 `src/index/presentation.rs` 的 `member_texts(lang, text)`：用 tree-sitter 解析一次 Kotlin / Java 文件，按 “名字所在行 + 名字” 给出每个成员的写法（Kotlin `function_declaration` / `property_declaration` / 带 val/var 的 `class_parameter`，Java `method_declaration` / `constructor_declaration` / `field_declaration`），类型照写的文本，多行压成一行；`= 表达式` 的函数和没写类型的属性只写名字和参数（我们不做类型推断）。`CodeIndex::member_texts(path)` 从磁盘读文件调它。Structure 窗口的 `Node.text` 和 File Structure（`Workspace::file_structure`）的标题用它；有类型的语言不再显示灰色种类。单元测试 `kotlin_members`、`java_members`。Linux 实测（nowinandroid 的 NiaAppState.kt）：Structure 和 Ctrl+F12 里显示 `navigationState: NavigationState`、`topLevelNavKeysWithUnreadResources: StateFlow<Set<NavKey>>`、`NavigationTrackingSideEffect(NavigationState): Unit`，`isOffline`（`= networkMonitor…` 推断的类型）只显示名字。
- 没做：推断的类型；File Structure 弹窗宽度固定 560，长签名被截断。
