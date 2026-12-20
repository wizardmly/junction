---
id: class-inplace-rename
title: 类在编辑器里改名（Shift+F6 就地改名，文件一起改）
features: [重构]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/class-inplace-rename
pr: 711
claimed: 2026-12-20
files: [src/ui/workspace/files.rs]
---

## 要做什么

“在编辑器里改名”已经覆盖局部变量、参数和成员，类仍然弹 Rename 对话框。IntelliJ 的 `KotlinMemberInplaceRenameHandler`（任何有名字的 Kotlin 声明）和 Java 的 `MemberInplaceRenameHandler`（`PsiClass` 也是成员）对类同样就地改名，完成时跑完整的 Rename，文件名和类同名时一起改名（`RenameKotlinClassifierProcessor.prepareRenaming`、Java 的类改名）。

## 进度

### 2026-12-20

- 认领。
- 做完。`ui::workspace::files::in_place_occurrences` 对 `is_class` 的种类（class / interface / enum / struct / protocol / trait）在 .kt / .java 文件里也返回就地改名；`PendingRename` 多了 `rename_file`（声明所在文件名和类名相同时为 true，此时即使别的文件里没有用处也等完成时收尾），`rename_elsewhere` 把它传给 `rename_symbol::rename`，文件改名后 `retarget_tabs` 换掉标签页。
- 测试 `a_class_is_renamed_in_the_editor`；Linux Xvfb 实测 nowinandroid。
- 剩下：跨文件改完后 Ctrl+Z 只撤销当前文件（同成员，IntelliJ 是全局撤销）；IntelliJ 类改名时还会提议改同名的变量 / 测试类（Rename Variables / Tests 对话框），没做。
