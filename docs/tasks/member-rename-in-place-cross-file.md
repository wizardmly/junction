---
id: member-rename-in-place-cross-file
title: Shift+F6 改成员名时在编辑器里直接改（别的文件也有用处的）
features: [在编辑器里改名]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/member-rename-in-place-cross-file
pr: 699
claimed: 2026-12-20
files: [src/ui/workspace/files.rs, src/ui/file_editor/rename_in_place.rs, src/ui/file_editor/templates.rs, src/index/nav.rs]
---

## 要做什么

接 member-rename-in-place（#698）：在别的文件也有用处的成员（公开属性、函数）照 IntelliJ 的 `MemberInplaceRenamer` 也在编辑器里改：先改本文件，Enter / 完成时再把其他文件的用处改掉；Esc 不动其他文件。

## 进度

### 2026-12-20

- 认领。
- 做完。`FileEditor::rename_in_place(name, occurrences, others, cx)` 多了 `others`（其他文件也有用处）；改名结束时 `finish_rename` 在名字变了时发 `FileEditorEvent::RenamedInPlace{old,new}`。结束的路径：Enter（`rename_enter`）、Tab / 在名字外编辑（`templates.rs` 的 `template_tab`、`template_edited` 走 `rename_ended`，名字不合法时改回原名并提示，不发事件）；Esc 不发。
- `workspace::files::in_place_occurrences` 改成返回（本文件的位置，其他文件的出现处）；成员的其他文件出现处存在 `Workspace.pending_rename`（`PendingRename{path, old, declaration, occurrences}`），收到事件后 `rename_elsewhere` 先 `save_all_editors`，再 `usecase::rename_symbol::rename(…, false)`，最后 `files_changed` 刷新索引和没改过的标签页。局部变量 / 参数仍要求所有出现处在本文件。
- 实测发现并修了一个老问题：`nav::SameSymbol::other_at` 把别的函数的命名实参 `f(x = …)` 当成同名属性的用处（对话框里也会勾上）。现在 Kotlin 里前面是 `(` / `,`、后面是单个 `=` 的名字标成 “a parameter (named argument)”，除非我们改的是主构造函数里的参数属性（`is_constructor_parameter`，解析声明文件看是不是 `class_parameter`）。单元测试 `named_arguments_name_parameters_not_properties`。
- Linux Xvfb 实测 nowinandroid ForYouViewModel.kt 第 99 行 `onboardingUiState`：输入 `Abc` 后 Esc，磁盘没有改动；输入 `boardState` 回车，声明和 ForYouScreen.kt、ForYouViewModelTest 里的 `viewModel.onboardingUiState` 跟着变，ForYouScreen.kt / ForYouScreenTest / ForYouScreenScreenshotTests 里 `onboardingUiState = …` 命名实参不变。
- 剩下的：类（会连带改文件名）；改名时的候选名字列表；跨文件改完后的全局撤销（现在 Ctrl+Z 只撤销当前文件，IntelliJ 是一次撤销所有文件）。
