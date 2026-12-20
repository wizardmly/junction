---
id: rename-related-tests
title: 类改名时提议一起改名的测试类（Rename Tests）
features: [重构]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/rename-related-tests
pr: 717
claimed: 2026-12-20
files: [src/usecase/rename_symbol.rs, src/index/goto_test.rs, src/index/service.rs, src/ui/rename_variables_dialog.rs, src/ui/rename_dialog.rs, src/ui/workspace/files.rs]
---

## 要做什么

接 rename-related-variables（#716）：IntelliJ 给不是测试的类改名时，还会找出名字里带着这个类名的测试类（`AutomaticTestRenamerFactory.TestsRenamer`：`ForYouViewModel` → `ForYouViewModelTest`），弹出 “Rename Tests”（“Rename tests with the following names to:”），勾选的测试类连同用处和文件名一起改。Rename 对话框里对应 “Rename tests” 选项（默认勾上）。

## 进度

### 2026-12-20

- 认领。
- 完成：
  - usecase：`Also` 加 `file`（类的声明文件，以类名命名时一起改名），`Renamed` 加 `moved`（这些文件的改名），`file_moves()` 统一遍历；`undo` / `redo` 改回 / 改过去所有文件，edits 按 `now()` 找到改名后的位置。测试 `renames_a_test_class_and_its_file_along`。
  - index：`goto_test::tests_named_after`（复用 Go to Test 的 `find`，只要名字包含类名、Kotlin / Java 的测试类；类本身是测试时没有），`is_test_path` 改 pub；服务 `CodeIndex::tests_named_after`。
  - UI：`rename_variables_dialog::Labels`（`VARIABLES` / `TESTS`：标题、说明、实体名，测试类那行改名时带文件）；工作区 `with_automatic_renames`（先变量后测试，各一个对话框）和 `choose_automatic`（对话框 → 每个选中的用 `rename_target` 找用处）；`Automatic` 记 kind 和对话框里的选项；撤销 / 重做 / 通知里的 Undo 都对每个改名的文件 `retarget_tabs`。
  - Rename 对话框：“Rename tests” 复选框（`RenameRequest::rename_tests`）。
- 没做：IntelliJ 限在模块及依赖它的模块里找（`moduleWithDependentsScope`），这里找整个项目；测试类判定只看测试源码目录（不看测试框架注解）；Rename inheritors。
