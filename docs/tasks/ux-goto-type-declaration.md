---
id: ux-goto-type-declaration
title: Go to Type Declaration（Ctrl+Shift+B）
features: 编辑器右键菜单 / 导航
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-goto-type-declaration
pr: 470
claimed: 2026-12-10
files: src/index/type_declaration.rs（新）, src/index/service.rs, src/index/mod.rs（一行）, src/ui/file_editor/implementations.rs, src/ui/file_editor.rs（注册、右键菜单 Go To 一行）, src/ui/keymap.rs, src/ui/workspace/search.rs, src/ui/dialogs/about.rs
---

## 要做什么

照 IntelliJ 的 GotoTypeDeclarationAction（Kotlin：KotlinTypeDeclarationProvider）补上 Navigate › Type Declaration：

- 快捷键 Ctrl+Shift+B（macOS ⇧⌘B），编辑器右键菜单 Go To、Keymap、Find Action 里都有。
- 光标在变量、参数、属性、字段、函数（声明或用处）上：跳到它的类型（函数是返回类型）的声明；`Flow<List<News>>` 跳 `Flow`（最外层）。
- 光标在类上就是类自己；枚举常量是它的枚举类。
- 没写类型时，看初始化是不是构造调用（`val repo = Repo()`、`var repo = new Repo<>()`）。
- 找不到时什么都不做（和 IntelliJ 一样）；多个时弹 “Choose Type” 列表。

## 进度
