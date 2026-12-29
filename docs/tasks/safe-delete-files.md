---
id: safe-delete-files
title: 项目视图删除文件时做 Safe delete（查引用，有引用时提醒）
features: [M7]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/safe-delete-files
pr:
claimed: 2026-12-29
files: [src/ui/file_menus.rs, src/ui/workspace/files.rs, src/index/service.rs, src/settings.rs, src/ui/settings_dialog.rs]
---

## 要做什么

现在项目视图里删除资源文件或类文件只弹一个确认框，删掉后引用它的代码直接编译不过。照 Android Studio：删除对话框带 “Safe delete (with usage search)”（默认勾上、记住选择），查到引用时弹 “Usages Detected”，可以 View Usages / Delete Anyway / Cancel。

## 进度
