---
id: ux-highlight-usages-keep-on-edit
title: 体验：Highlight Usages in File 的高亮在编辑后保留（照 IntelliJ）
features: "Highlight Usages in File"
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-highlight-usages-keep-on-edit
pr: 446
claimed: 2026-12-09
files:
  - src/ui/file_editor/caret_usages.rs
---

## 要做什么

IntelliJ 的 Highlight Usages in File（Ctrl+Shift+F7）用 `HighlightManager.addRangeHighlight(..., hideByTextChange = false, ...)` 加高亮：打字不会清掉，高亮随文本移动，只有 Esc 或在某处再按一次才清。Junction 一打字就清掉了。

另外 FEATURES 里记的“没做 N usages found 提示”：IntelliJ 是写到状态栏的 info 文字里，而新 UI 默认把导航栏放在状态栏，这时 `InfoAndProgressPanel` 不显示状态文字，所以 AS 里默认看不到这句提示，不算缺口。

## 进度

- 2026-12-09：做完。
  - `ui/file_editor/caret_usages.rs`：钉住（Ctrl+Shift+F7）时编辑不再取消，改走新的 `follow_pinned_edit`：从编辑器的 `RangeDecorationCollection::get_ranges` 取回已随编辑移动的范围（编辑器的 decorations 本来就会 `adjust_for_edit`），丢掉变空的，重算 error stripe 用的行号和读 / 写，更新 `ranges`（F3 / Shift+F3 用）和 `text_len`。全删光时取消钉住。
  - 光标处自动高亮（没钉住时）仍然打字就清，和 IntelliJ 的 IdentifierHighlighterPass 一样。
  - “N usages found” 不做：IntelliJ 写在状态栏 info 文字，新 UI 默认导航栏在状态栏时 `InfoAndProgressPanel` 不显示它。
  - 顺带实测了大文件打字延迟：9600 行的 Kotlin 文件里，每次按键编辑器要跑的回调（update_markers / problems / inspections / previews、follow_* 等）各自都在 0.35ms 以内，主线程大部分时间空闲，没有瓶颈可优化（Xvfb 用的是软件渲染 llvmpipe，渲染耗时不代表真机）。
