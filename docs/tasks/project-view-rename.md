---
id: project-view-rename
title: 项目视图里重命名资源文件和类文件时，资源名、类名和引用一起改
features: [M7]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/project-view-rename
pr: 866
claimed: 2026-12-29
files: [src/index/resource_rename.rs, src/index/service.rs, src/domain/rename.rs, src/usecase/rename_symbol.rs, src/ui/file_menus.rs, src/ui/workspace/files.rs, src/ui/rename_dialog.rs, src/index/file_rename.rs, src/domain/android_resources.rs]
---

## 要做什么

现在项目视图里重命名 `res/drawable/ic_x.xml`、`res/layout/a.xml` 这类文件只改文件名，`R.drawable.ic_x`、`@layout/a`、ViewBinding 类名都不跟着改，项目直接编译不过；代码里 Shift+F6 改这类资源提示不支持。重命名和类同名的 `.java` / `.kt` 文件也不改类名（Java 会编译不过）。照 Android Studio：这些重命名走 Rename 重构，文件和引用一起改。

## 进度

- 2026-12-29：做完。项目视图的 Rename（`file_menus::rename`）遇到资源文件或类文件时发 `FileAction::RefactorRename`：
  - 资源文件：`CodeIndex::resource_file_target` 出引用列表，走同一个 Rename 对话框；`with_automatic_renames` 用 `CodeIndex::resource_files` 把各目录的文件作为 `Also` 一起改名，layout 再加 `rename_symbol::binding_rename`（只改 import 过 `databinding.` 的文件）。代码里 Shift+F6 改文件资源也走这条。
  - 类文件：`index::file_rename::class_named_after_file` 判断，走类重命名（默认勾选 Rename file）。
  - 坑：`rename_with` 现在先检查目标文件是否已存在、资源名是否合法，再写任何文件（`ProjectFiles::exists`）。
  - 剩下（以后另开任务）：移动 / 删除资源文件时的引用处理、资源文件的 Safe Delete、id 重命名。
