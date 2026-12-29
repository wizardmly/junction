---
id: move-code-references
title: 移动类和包时更新 package 声明与引用
features: [M7]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/move-code-references
pr: 869
claimed: 2026-12-29
files: [src/domain/move_code.rs, src/index/move_refactoring.rs, src/usecase/rename_symbol.rs, src/ui/file_menus.rs, src/ui/workspace/files.rs]
---

## 要做什么

项目视图里移动（F6、拖放、剪切粘贴）和复制 `.kt` / `.java` 文件或包目录时，像 Android Studio 的 Move / Copy 重构一样处理代码：改 `package` 声明、各处的 import 和全限定名、XML 和清单里的类名，补上缺的 import，删掉多余的 import；可以撤销。现在只移动文件，移完编译就失败。

## 进度

- 2026-12-29：做完。
  - `index::move_refactoring`：`plan` 算出要搬的文件、改名的全限定名和要查用法的声明（搬走文件的顶层声明，以及原包里被它们用到的声明）；`CodeIndex::move_refactoring` 跑 Find Usages 后 `edits` 生成各文件新内容。
  - `domain::move_code`：`requalify`、清单相对类名、`set_package`、增删 import。
  - `usecase::rename_symbol::move_files` 写文件再 `git mv`，返回 `Renamed`，撤销走 Rename 的那套。
  - UI：`file_menus::transfer_to` 里换包的移动发 `FileAction::MoveCode`；复制走 `repackage`。文件搬走后原包目录保留，整个目录搬走时清掉空目录。
  - 虚拟屏在 Jetchat 上实测：移动 `NavActivity.kt`（清单、import、补 `JetchatApp`）、撤销、移动 `widget` 包、复制到别的包。
  - 剩下：冲突检查、从多类文件里移出单个类。
