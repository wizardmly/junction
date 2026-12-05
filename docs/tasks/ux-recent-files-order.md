---
id: ux-recent-files-order
title: Recent Files 按 IntelliJ 的顺序：当前文件在第一行，默认选中上一个文件
features: [Recent Files（Ctrl+E）]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-recent-files-order
pr: 366
claimed: 2026-12-05
files: [src/ui/navigate.rs, src/ui/workspace/navigation.rs]
---

## 要做什么

Ctrl+E 的 Recent Files 之前把当前文件放在列表最后、选中第一行。IntelliJ 的 Switcher（`Switcher.kt` / `RecentFilesPopup`）按最近使用排序，当前文件在第一行，然后 `files.setSelectedIndex(1)` 选中上一个文件，Ctrl+E Enter 切回上一个文件，再按一次又切回来。改成和 IntelliJ 一样。

## 进度

- 2026-12-05：`navigate.rs` 的 `Picker` 加 `selected`（打开时选中的行），新增 `pick_from_list_at(title, items, indents, selected, on_pick, …)`，`pick_from_list` 转调它（选中 0）。`recent_files_popup` 按 `recent_files` 顺序列出，当前文件放第一行，有当前文件时选中第 1 行。顺手删掉了没用的 `on_pick` / `recent` 变量。nowinandroid 上实测：打开 NiaApp.kt、MainActivity.kt，Ctrl+E 列出 MainActivity.kt、NiaApp.kt 并选中 NiaApp.kt，Enter 后再 Ctrl+E 列出 NiaApp.kt、MainActivity.kt 并选中 MainActivity.kt。输入过滤后仍选中第一个匹配项。
