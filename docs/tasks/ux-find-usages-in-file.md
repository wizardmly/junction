---
id: ux-find-usages-in-file
title: Find Usages in File（Ctrl+F7）
features: [M7]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-find-usages-in-file
pr:
claimed: 2026-12-18
files: [src/domain/usages_in_file.rs, src/ui/file_editor/usages_in_file.rs, src/ui/file_editor/caret_usages.rs, src/ui/workspace/menu.rs, src/ui/keymap.rs]
---

## 要做什么

照 IntelliJ 的 `FindUsagesInFile`（Ctrl+F7，`FindUsagesManager.findUsagesInEditor`）：光标处符号在当前文件里的第一个用处（不含声明）被选中；
之后查找栏没开时 F3 / Shift+F3 跳到光标后 / 前的下一个用处，到头时提示 “Usages of x not found, press F3 to search from the top”，
再按一次从头找；文件里没有用处时提示 “Usages of x not found in 'File.kt'”。Edit › Find Usages 子菜单和 Keymap 页里也有。

## 进度
