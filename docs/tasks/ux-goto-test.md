---
id: ux-goto-test
title: Go to Test（Ctrl+Shift+T）
features: 编辑器右键菜单 / 导航
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-goto-test
pr: 471
claimed: 2026-12-10
files: src/index/goto_test.rs（新）, src/index/service.rs, src/index/mod.rs（一行）, src/ui/file_editor/implementations.rs, src/ui/file_editor.rs（注册、事件、右键菜单 Go To 一行）, src/ui/file_editor/generate.rs（create_test 可见性）, src/ui/workspace/files.rs, src/ui/navigate.rs（SymbolRow.action）, src/ui/workspace/navigation.rs（一行）, src/ui/keymap.rs, src/ui/workspace/search.rs, src/ui/dialogs/about.rs
---

## 要做什么

照 IntelliJ 的 GotoTestOrCodeHandler（JavaTestFinder、TestFinderHelper）补上 Navigate › Test：

- 快捷键 Ctrl+Shift+T（macOS ⇧⌘T），编辑器右键菜单 Go To、Keymap、Find Action 里都有。
- 从普通类：找名字里含这个类名的测试类（在 src/test、androidTest 等测试目录里，或名字像测试），名字最接近的排前面；弹出 “Choose Test for X (N found)”，最后一行是灯泡图标的 “Create New Test…”（打开已有的 Create Test 对话框）；没有测试时只有这一行。
- 从测试类：按 IntelliJ 的 collectPossibleClassNamesWithWeights 把测试类名拆成词，找这些词连起来的非测试类，长的优先；一个直接跳，多个弹 “Choose Test Subject for X (N found)”，没有时提示 “No test subjects found”。

## 进度
