---
id: ux-bookmarks-empty-popup
title: 没有书签时 Show All Bookmarks 也打开 Bookmarks 弹窗，不弹标题错误的通知
features: [书签]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-bookmarks-empty-popup
pr: 423
claimed: 2026-12-08
files: [src/ui/workspace/navigation.rs, src/ui/navigate.rs]
---

## 要做什么

没有书签时按 Shift+F11（Show All Bookmarks），右下角弹出一个标题为 “Go to Declaration” 的通知（复用了 Go to Declaration 的 `nav_hint`），标题不对。IntelliJ 照样打开 Bookmarks 弹窗，列表里是空状态文字（BookmarkBundle：`status.text.no.bookmarks.added` “No bookmarks added.”、`status.text.add.bookmark.with.shortcut` “Add Bookmark ({0}) to code lines,” 和 `status.text.add.bookmark.next.line` “symbols, files, and directories.”）。

## 进度

- 2026-12-08：`Workspace::show_bookmarks` 不再在没有书签时调用 `nav_hint`，改用新加的 `navigate::pick_from_list_or_empty`，空列表时在弹窗里居中显示三行 IntelliJ 的文案，快捷键从键位表取 `ToggleBookmark` 的绑定（默认 F11）。`ListPicker` 新加 `empty` 字段，没有条目时显示它，过滤没结果时仍显示 “Nothing found”。顺手删掉已经没人调用的 `pick_from_list`（File Structure 改用 `pick_from_list_at` 之后就没用了）。Linux 实测：没有书签时 Shift+F11 打开 Bookmarks 弹窗显示 “No bookmarks added. / Add Bookmark (F11) to code lines, / symbols, files, and directories.”；加一个书签后列表显示 “UserDataRepository.kt:30”。
