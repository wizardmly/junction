---
id: ux-goto-test
title: Go to Test（Ctrl+Shift+T）
features: 编辑器右键菜单 / 导航
status: done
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

- 2026-12-10：做完。
  - `src/index/goto_test.rs`（新）：`source_class(path, symbols, line)`（光标所在最外层类 → 文件第一个类 → 文件名）；`find(index, path, name) -> Found {name, is_test, targets}`：测试类找被测类用 `possible_subjects`（IntelliJ 的 collectPossibleClassNamesWithWeights，`words` 照 NameUtilCore.splitNameIntoWordList 拆词），普通类在测试文件里找名字含它的类，排序照 calcTestNameProximity（出现位置 + 多出的长度，同分按名字）；`is_test_path` 在 Find in Files 的测试判断上加了 Android 测试源集（`src/testDemo`、`src/androidTestProd`、`src/jvmTest`）；`title(&found)`。测试 `splits_names_into_words`、`classes_and_their_tests`。
  - `CodeIndex::tests_for`（后台按当前文本解析）。
  - `FileEditor::goto_test`：测试类没找到时提示 “No test subjects found”，有就发 `ChooseTargets`；普通类发新事件 `FileEditorEvent::ChooseTests`（Java / Kotlin 之外的文件用 `ChooseTargets`，没有时提示 “No tests found”）。
  - 工作区 `choose_targets(title, targets, at, action, …)`（`src/ui/workspace/files.rs`）把原来 ChooseTargets 的弹窗抽出来，可以在最后加一个动作行；`SymbolRow.action` 行画灯泡图标和普通字体的名字，选中时用空 path 的 Target 区分，调 `FileEditor::create_test`（改成 `pub(crate)`）。
  - `create_test`：光标不在类里时取文件里第一个顶层类（Go to Test 从文件头调用时用得上）。
  - 动作 `file_editor::GotoTest`，Ctrl+Shift+T / ⇧⌘T（`secondary-shift-t`）；右键菜单 Go To 最后一项 “Test”；Keymap Navigate 下 “Test”（IntelliJ id GotoTest）；Find Action “Go to Test”；Help › Keyboard Shortcuts。
  - Xvfb 实测（nowinandroid）：NiaAppState.kt 第 80 行弹出 “Choose Test for NiaAppState (1 found)”，NiaAppStateTest（testDemo）和 Create New Test…，回车打开测试；在 NiaAppStateTest 里按 Ctrl+Shift+T 直接跳回 NiaAppState 第 75 行；DaosModule.kt 弹出 “(0 found)” 只有 Create New Test…，光标在类里和第 17 行时回车都打开 Create Test（DaosModuleTest）。
  - 剩下：不看测试框架（@Test、TestCase）判断测试类，只看目录和名字；不按模块依赖限定范围。
