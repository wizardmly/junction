---
id: ux-usages-stripe
title: 编辑器 error stripe（错误、警告、用处标记）
features: [编辑器 error stripe]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-usages-stripe
pr: 380
claimed: 2026-12-06
files: [src/ui/file_editor/error_stripe.rs, src/ui/file_editor/caret_usages.rs, src/ui/file_editor.rs]
---

## 要做什么

IntelliJ 编辑器滚动条右边有 error stripe：每个错误、警告、高亮的用处、搜索命中在全文件中的位置画一道短横，点击跳过去。Junction 的编辑器没有（diff / merge 视图有自己的 stripe）。

## 进度

- 2026-12-06：新模块 `src/ui/file_editor/error_stripe.rs`：`render_error_stripe` 在编辑器右边画 10px 宽的一条（`canvas`），标记来自 `FileEditor::problems()`（错误 / 警告）和 `CaretUsages::lines`（`paint_usages` 时一次遍历算出各处所在行，读 / 写分色），位置 `mark_y` = 行号 / 总行数（`RopeExt::lines_len`）× 高度；颜色照 IntelliJ 各属性的 ERROR_STRIPE_COLOR。点击用 `line_at`：4px 内有标记就跳到标记的行，否则跳到那个位置的行（`FileEditor::go_to`）。`file_editor.rs` 只加了模块和 render 里的一行。单元测试 `clicks_snap_to_nearby_marks`。nowinandroid 实测：InterestsViewModel.kt 里 `selectedTopicId` 的两处（51 行写、57 行读）在 stripe 上是粉、灰绿两道。
- 没做：Find 的命中、VCS 改动、书签的标记；悬停时的提示；IntelliJ stripe 顶部的问题计数小部件。
