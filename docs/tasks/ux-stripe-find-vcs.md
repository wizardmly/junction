---
id: ux-stripe-find-vcs
title: error stripe 加上 Find 命中、VCS 改动和书签的标记
features: [编辑器 error stripe]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-stripe-find-vcs
pr: 381
claimed: 2026-12-06
files: [src/ui/file_editor/error_stripe.rs, src/ui/find_bar.rs, src/ui/file_editor.rs]
---

## 要做什么

ux-usages-stripe（#380）做的 error stripe 只标错误、警告和高亮的用处。IntelliJ 的 stripe 还标编辑器 Find 的命中（TEXT_SEARCH_RESULT_ATTRIBUTES 的 ERROR_STRIPE_COLOR）和相对上次提交的改动（`LineStatusMarkerRenderer` 的 error stripe 高亮，thin mark，`VcsApplicationSettings.SHOW_LST_ERROR_STRIPE_MARKERS` 默认开）。

## 进度

- 2026-12-06：`FindBar::matches()` 公开命中范围；`file_editor.rs` 在构造时 `cx.observe(&find)`，Find 栏变了编辑器跟着重画。`render_error_stripe`：Find 栏 `open` 时每个命中按 `offset_to_point` 算行（同一行只画一道），颜色暗色 #72d6d6、浅色 #c47233（expUI 配色里的 TEXT_SEARCH_RESULT_ATTRIBUTES）；`self.hunks` 画成左边 2px 宽的细条，从 `new.start` 到 `new.end`（至少 2px），新增 / 修改 / 删除用 `status_added` / `status_modified` / `status_deleted`，和 gutter 一样。画的顺序：改动、命中、用处、问题（问题在最上面）。点击吸附也算改动的起始行。nowinandroid 实测：InterestsViewModel.kt 加两行、改一行后 stripe 左边有绿、蓝细条，Ctrl+F 输入 `topic` 后各命中行出现青色短横。
- 2026-12-06：行书签（`Bookmarks::of_file(bookmark_file())` 里 `place()` 有行的）也画短横，颜色照 IntelliJ 的 BOOKMARKS_ATTRIBUTES：新 UI 暗色 #f7e9c6，浅色（Default 方案）黑色；IntelliJ 的书签是 `addPersistentLineHighlighter(BOOKMARKS_ATTRIBUTES)`，会上 stripe。书签变了编辑器已经通过 `observe_global::<Bookmarks>` 重画。
- 没做：悬停提示；顶部的问题计数小部件。
