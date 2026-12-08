---
id: ux-bookmarks-empty-popup
title: 没有书签时 Show All Bookmarks 也打开 Bookmarks 弹窗，不弹标题错误的通知
features: [书签]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-bookmarks-empty-popup
pr:
claimed: 2026-12-08
files: [src/ui/workspace/navigation.rs, src/ui/navigate.rs]
---

## 要做什么

没有书签时按 Shift+F11（Show All Bookmarks），右下角弹出一个标题为 “Go to Declaration” 的通知（复用了 Go to Declaration 的 `nav_hint`），标题不对。IntelliJ 照样打开 Bookmarks 弹窗，列表里是空状态文字（BookmarkBundle：`status.text.no.bookmarks.added` “No bookmarks added.”、`status.text.add.bookmark.with.shortcut` “Add Bookmark ({0}) to code lines,” 和 `status.text.add.bookmark.next.line` “symbols, files, and directories.”）。

## 进度
