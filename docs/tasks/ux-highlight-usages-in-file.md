---
id: ux-highlight-usages-in-file
title: Highlight Usages in File（Ctrl+Shift+F7 / ⇧⌘F7）
features: [Highlight Usages in File]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-highlight-usages-in-file
pr: 375
claimed: 2026-12-06
files: [src/ui/file_editor/caret_usages.rs, src/ui/file_editor.rs, src/ui/workspace/search.rs, src/ui/dialogs/about.rs]
---

## 要做什么

IntelliJ / Android Studio 的 Highlight Usages in File（Ctrl+Shift+F7，macOS ⇧⌘F7）：把光标处符号在文件里的所有用处用搜索结果的颜色高亮并保留（光标移开也不消失），F3 / Shift+F3 在各处间跳，Esc 清掉。

## 进度

- 2026-12-06：在 `src/ui/file_editor/caret_usages.rs`（ux-caret-usages 的模块）里加 `pinned` 状态。`highlight_usages_in_file` 用和光标高亮相同的 `usages_at` 找出各处，颜色换成 IntelliJ 的 SEARCH_RESULT / WRITE_SEARCH_RESULT（Dark `#2d543f` / `#66313f`，Light `#ccccff` / `#ffcdff`），固定住后光标移动不再重算；在已高亮的某处再按一次就清掉；没有用处时提示 “No usages found”。`step_pinned_usages`：Find 栏没开时 F3 / Shift+F3 选中下一处 / 上一处（到头绕回），`file_editor.rs` 的 `step_search` 开头加了一行；`clear_pinned_usages`：Esc（`CloseFindBar` 里 Find 栏没开时）清掉。打字也会清掉。Find Action 和快捷键表加了条目。nowinandroid 实测：InterestsViewModel.kt 第 51 行 `selectedTopicId` 上按 Ctrl+Shift+F7，各处高亮，光标移开仍在，F3 跳到第 57 行那处并选中，Esc 后消失。
- 没做：按语义区分同名符号（同 ux-caret-usages，`data class Interests` 里同名的 `selectedTopicId` 也会被高亮）；状态栏的 “N usages found” 提示（Junction 没有状态栏消息）；编辑后保留高亮。
