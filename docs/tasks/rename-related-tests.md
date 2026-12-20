---
id: rename-related-tests
title: 类改名时提议一起改名的测试类（Rename Tests）
features: [重构]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/rename-related-tests
pr:
claimed: 2026-12-20
files: [src/usecase/rename_symbol.rs, src/index/goto_test.rs, src/index/service.rs, src/ui/rename_variables_dialog.rs, src/ui/rename_dialog.rs, src/ui/workspace/files.rs]
---

## 要做什么

接 rename-related-variables（#716）：IntelliJ 给不是测试的类改名时，还会找出名字里带着这个类名的测试类（`AutomaticTestRenamerFactory.TestsRenamer`：`ForYouViewModel` → `ForYouViewModelTest`），弹出 “Rename Tests”（“Rename tests with the following names to:”），勾选的测试类连同用处和文件名一起改。Rename 对话框里对应 “Rename tests” 选项（默认勾上）。

## 进度

### 2026-12-20

- 认领。
