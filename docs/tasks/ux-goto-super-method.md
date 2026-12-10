---
id: ux-goto-super-method
title: Go to Super Method（Ctrl+U）
features: 编辑器右键菜单 / 导航
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-goto-super-method
pr: 469
claimed: 2026-12-10
files: src/index/hierarchy.rs, src/index/service.rs, src/ui/file_editor/implementations.rs, src/ui/file_editor.rs（注册、右键菜单 Go To 一行）, src/ui/keymap.rs, src/ui/workspace/search.rs, src/ui/dialogs/about.rs
---

## 要做什么

照 IntelliJ 的 GotoSuperAction（Java：JavaGotoSuperHandler；Kotlin：KotlinGoToSuperDeclarationsHandler）补上 Navigate › Super Method：

- 快捷键 Ctrl+U（macOS ⌘U），编辑器右键菜单 Go To 子菜单、Keymap、Find Action 里都能找到。
- 光标所在最内层的函数 / 方法 / 属性：跳到它覆盖或实现的上层声明（就是 gutter 上 I↑ / O↑ 指向的那些）；类里（不在成员里）：跳到它继承或实现的类型。
- 只有一个目标直接跳；多个时弹出选择列表，标题按 IntelliJ：Java 方法 "Choose super method"、Java 类 "Choose super class or interface"；Kotlin "Choose Super Function" / "Choose Super Property" / "Choose Super Class or Interface"。
- 没有上层声明时什么都不做（和 IntelliJ 一样）。
- 右键菜单里的文字跟着光标处变：Super Method / Super Property（Kotlin）/ Super Class（Kotlin 类）/ Super Class or Interface（Java 类）。

## 进度
