---
id: move-code-references
title: 移动类和包时更新 package 声明与引用
features: [M7]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/move-code-references
pr:
claimed: 2026-12-29
files: [src/domain/move_code.rs, src/index/move_refactoring.rs, src/usecase/move_code.rs, src/ui/file_menus.rs, src/ui/workspace/files.rs]
---

## 要做什么

项目视图里移动（F6、拖放、剪切粘贴）和复制 `.kt` / `.java` 文件或包目录时，像 Android Studio 的 Move / Copy 重构一样处理代码：改 `package` 声明、各处的 import 和全限定名、XML 和清单里的类名，补上缺的 import，删掉多余的 import；可以撤销。现在只移动文件，移完编译就失败。

## 进度
