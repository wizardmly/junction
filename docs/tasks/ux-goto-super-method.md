---
id: ux-goto-super-method
title: Go to Super Method（Ctrl+U）
features: 编辑器右键菜单 / 导航
status: done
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

- 2026-12-10：做完。
  - `src/index/hierarchy.rs`：`enum SuperOf {Method, Property, Class}`（`menu_text`、`title` 按语言给 IntelliJ 的文字）；`enclosing(symbols, line)` 找行所在最内层的成员或类型；`super_targets(index, path, text, symbols, line)`：成员用 `marks_with` 只算它和它所在的类，取同一行的向上标记（I↑ / O↑）的目标；类型按 `supers` 顺序，用 `Scopes::meant` 认出同名类，认不出时取 `declaration()`。测试 `go_to_super_from_members_and_types`。
  - `src/index/service.rs`：`CodeIndex::super_targets`（后台按当前文本解析）、`super_of(path, line)`（右键菜单用索引里的符号定文字）。
  - `src/ui/file_editor/implementations.rs` `goto_super`：有目标时发 `FileEditorEvent::ChooseTargets`（一个目标时工作区直接跳，多个弹列表），没有就不动。
  - 动作 `file_editor::GotoSuperMethod`，Ctrl+U / ⌘U（`secondary-u`）；右键菜单 Go To 第三项；Keymap Navigate 下 “Super Method”（IntelliJ id GotoSuperMethod）；Find Action “Go to Super Method”；Help › Keyboard Shortcuts。
  - Xvfb 实测（nowinandroid）：OfflineFirstNewsRepository.kt 第 60 行（getNewsResources 参数里）Ctrl+U 跳到 NewsRepository.kt 第 44 行；NewsRepository 第 40 行右键 Go To 显示 “Super Class  Ctrl+U”，点了跳到 SyncUtilities.kt 的 `interface Syncable`；临时改成 `: Syncable, Synchronizer` 后 Ctrl+U 弹出两项的选择列表。
  - 剩下：没下载源码的库父类型（`CoroutineWorker`、`Application`）不在索引里，列不出来；Java 的 lambda（IntelliJ 会跳到函数式接口的方法）没做。
