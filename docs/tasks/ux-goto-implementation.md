---
id: ux-goto-implementation
title: Go to Implementation(s)（Ctrl+Alt+B / ⌥⌘B）
features: [实现标记弹窗与库源码导航]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-goto-implementation
pr: 371
claimed: 2026-12-06
files: [src/index/service.rs, src/ui/file_editor/implementations.rs, src/ui/file_editor.rs, src/ui/workspace/search.rs, src/ui/dialogs/about.rs]
---

## 要做什么

IntelliJ / Android Studio 最常用的导航之一 Go to Implementation(s)（Ctrl+Alt+B，macOS ⌥⌘B）Junction 没有，只能点左边栏的实现标记。补上：光标在接口、类或方法的声明或用处上，一个实现直接跳，多个弹出选择列表。

## 进度

- 2026-12-06：`CodeIndex::implementations(path, text, offset)`：光标处是声明就用它，否则用 `nav::definitions` 解析到唯一的声明；读声明所在文件，`hierarchy::gutter_marks` 取这一行向下的标记（Implemented / Overridden），标题用 `GutterMark::title`（函数补 `signature`）；Overridden（本身不是抽象的类 / 方法）把声明自己插到第一行，和 IntelliJ 一样。编辑器新模块 `src/ui/file_editor/implementations.rs` 的 `goto_implementation` 发出已有的 `FileEditorEvent::ChooseTargets`（光标下方弹出，一个目标时工作区直接跳），没有实现时提示 “No implementations found”，解析不到声明时提示 “Cannot find declaration to go to”。`file_editor.rs` 只加了动作、`secondary-alt-b` 快捷键、`on_action` 和右键菜单的一行；Find Action（Code 组）和快捷键表加了条目。nowinandroid 实测：InterestsViewModel.kt 里参数类型 `UserDataRepository` 和调用 `userDataRepository.setTopicIdFollowed` 上按 Ctrl+Alt+B，都弹出 3 个实现（Fake / OfflineFirst / Test）。没做：语言服务器的 `textDocument/implementation`（现在只用内置索引），局部匿名类 / lambda 实现。
