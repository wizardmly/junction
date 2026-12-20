---
id: member-rename-in-place
title: Shift+F6 改成员名时在编辑器里直接改（用处都在本文件的）
features: [在编辑器里改名]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/member-rename-in-place
pr: 698
claimed: 2026-12-20
files: [src/ui/workspace/files.rs, src/ui/file_editor/rename_in_place.rs]
---

## 要做什么

#693 让局部变量、参数的 Shift+F6 在编辑器里直接改名（`VariableInplaceRenamer`）。AS 对成员也是在编辑器里改（`MemberInplaceRenamer`），Junction 还是弹对话框。这次先做用处都在本文件的成员（private 属性、函数最常见），在别的文件也有用处的成员留给下一个任务。

## 进度

### 2026-12-20

- 认领。
- 做完这一部分。`workspace::files::in_place_occurrences(target, path, text)` 决定在编辑器里改还是开对话框：局部变量 / 参数照旧（所有出现处都是本文件代码）；property / function / method / constant / enum member / field 只要求代码里（`code && other.is_none()`）的出现处都在本文件，注释、字符串和标成别的符号的出现处不改（IntelliJ 就地改名默认不搜注释）。排除：出现处那行有 `override` 的（IntelliJ 先问基类）、Java 字段且文件里有 `getX(` / `setX(` / `isX(`（IntelliJ 提议改访问器）。之后还是 `FileEditor::rename_in_place`。
- Linux Xvfb 实测（nowinandroid ForYouViewModel.kt：`shouldShowOnboarding` 在编辑器里改，第 103 行同名 lambda 参数不动；`isSyncing` 走对话框）。
- 剩下的：在别的文件也有用处的成员（IntelliJ 先在编辑器里改本文件，Enter / 完成时再跑一次完整的 Rename 改其他文件），要在模板结束（Enter、Tab、在别处编辑）时把新名字交给 workspace；类（会连带改文件名）；改名时的候选名字列表。新建任务 member-rename-in-place-cross-file 时接着做。
