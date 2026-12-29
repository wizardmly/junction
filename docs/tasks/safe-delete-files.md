---
id: safe-delete-files
title: 项目视图删除文件时做 Safe delete（查引用，有引用时提醒）
features: [M7]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/safe-delete-files
pr: 867
claimed: 2026-12-29
files: [src/ui/file_menus.rs, src/ui/workspace/files.rs, src/index/service.rs, src/settings.rs, src/ui/settings_dialog.rs]
---

## 要做什么

现在项目视图里删除资源文件或类文件只弹一个确认框，删掉后引用它的代码直接编译不过。照 Android Studio：删除对话框带 “Safe delete (with usage search)”（默认勾上、记住选择），查到引用时弹 “Usages Detected”，可以 View Usages / Delete Anyway / Cancel。

## 进度

- 2026-12-29：做完。`file_menus::delete_files` 对文件夹、`.kt` / `.java`、资源文件弹带复选框的对话框（设置 `safe_delete_when_delete`）；勾上时发 `FileAction::SafeDelete`，`CodeIndex::delete_usages` 查顶层声明（复用 Find Usages）和资源引用（layout 带 ViewBinding 类名），去掉要删的文件里的命中。
  - 坑：`dialogs::choose` 里按 Enter 只关对话框，不跑默认按钮（原来就这样，另开任务再改）。
  - 剩下：Android 视图的包节点（虚拟路径 `\u{1}…`）没有右键菜单、Delete、Rename；values 文件删除时不查里面的值。
