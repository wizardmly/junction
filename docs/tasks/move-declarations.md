---
id: move-declarations
title: 编辑器里 F6：把 Kotlin 顶层声明移到别的文件 / 包
features: 重构 › Move
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/move-declarations
pr: 926
claimed: 2027-01-01
files: src/index/move_declarations.rs, src/index/move_refactoring.rs, src/usecase/rename_symbol.rs, src/ui/file_editor/, src/ui/workspace/move_element.rs, src/index/nav.rs
---

## 要做什么

Android Studio 在 Kotlin 编辑器里按 F6（Refactor › Move）打开 “Move” 对话框：Package、File name，和文件里
顶层声明的勾选列表（光标所在的默认勾上）。确定后把声明（连注释、注解）移到目标文件，补 / 删 import，更新别处的引用，
private 可见性冲突弹 “Problems Detected”。对照 `K2MoveModel` / `K2MoveDialog`。现在 Junction 只能移动整个文件。

## 进度

- 2027-01-01：做完。
  - 计算部分在 `index/move_declarations.rs`（`declarations` 列顶层声明，`searches` 决定要查哪些名字的引用，`edits` 出改动和冲突），
    引用用现有的 Find Usages（`CodeIndex::move_declarations`）。
  - `Renamed` 多了 `created` / `deleted`，撤销 / 重做会删掉新建的文件、写回删掉的；`ProjectFiles` 多了 `remove`。
  - 界面在 `ui/workspace/move_element.rs`（对话框、写盘、标签页跟随）。整个文件的声明全勾且文件名不变时走整文件移动。
  - 顺带修了 `nav::word_columns`：Kotlin / Dart 里 `$` 后面的名字算引用（以前 `"$name$mark"` 里的 `mark` 搜不到）。
  - 在 Xvfb 里用一个小 Kotlin 工程验证过：移一个 / 移全部、撤销、重做、冲突提示、Java 文件里 F6。
  - 没做：移进类 / object、成员上下移、对话框里选目录；只测了 Linux。
  - 发现但没动：编辑器打开的文件在磁盘上被外部改掉时不一定马上重载，这时移动会提示 “Files have changed” 而不动文件。
