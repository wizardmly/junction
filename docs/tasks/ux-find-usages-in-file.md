---
id: ux-find-usages-in-file
title: Find Usages in File（Ctrl+F7）
features: [M7]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-find-usages-in-file
pr: 649
claimed: 2026-12-18
files: [src/domain/usages_in_file.rs, src/ui/file_editor/usages_in_file.rs, src/ui/file_editor/caret_usages.rs, src/ui/workspace/menu.rs, src/ui/keymap.rs]
---

## 要做什么

照 IntelliJ 的 `FindUsagesInFile`（Ctrl+F7，`FindUsagesManager.findUsagesInEditor`）：光标处符号在当前文件里的第一个用处（不含声明）被选中；
之后查找栏没开时 F3 / Shift+F3 跳到光标后 / 前的下一个用处，到头时提示 “Usages of x not found, press F3 to search from the top”，
再按一次从头找；文件里没有用处时提示 “Usages of x not found in 'File.kt'”。Edit › Find Usages 子菜单和 Keymap 页里也有。

## 进度

- 2026-12-18：做完。
  - `domain::usages_in_file`：`From`（Start / End / AfterCaret / BeforeCaret）和 `sibling`（照 `FindUsagesManager.findSiblingUsage`），`without_declaration`；2 个测试。
  - `ui/file_editor/usages_in_file.rs`：动作 `file_editor::FindUsagesInFile`（Ctrl+F7 / ⌘F7），用 `caret_usages::find_usages_at_caret`（改成 `pub(super)`）找本文件里的用处，再用 `CodeIndex::go_to` 去掉声明（光标在声明上，或目标在本文件里）；选中第一个，状态存在 `FileEditor.usages_in_file`（用处、文本 hash、名字、`again`）。`step_usages_in_file`：`step_search` 在查找栏没开时先问它，再问 Highlight Usages in File 的 `step_pinned_usages`；到头时提示并置 `again`，下一次从头 / 尾找；文本变了就清掉，回到原来的 F3。
  - Ctrl+F（`open_find`）、Find Word at Caret、Highlight Usages in File 会清掉这个状态。
  - Edit › Find Usages 子菜单加在 Highlight Usages in File 前面，Keymap 页 Edit › Find 组。
  - Linux Xvfb 实测：声明上 Ctrl+F7 选中第一个用处（5:22），F3 到 6:27、7:24，再 F3 提示 “press F3 to search from the top”，再 F3 回到 5:22，Shift+F3 提示 “press Shift+F3 to search from the bottom”；没有用处的参数提示 “Usages of unused not found in 'Usages.kt'”。
  - 没做：提示里的符号类型；IntelliJ 在别的文件里跳过去的情况（这里只在当前文件）。
