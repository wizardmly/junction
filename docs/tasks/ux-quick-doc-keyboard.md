---
id: ux-quick-doc-keyboard
title: 体验：Ctrl+Q（macOS F1）在光标处打开 Quick Documentation
features: "16. 代码导航 / Quick Documentation"
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-quick-doc-keyboard
pr: 362
claimed: 2026-12-04
files:
  - src/ui/file_editor/quick_doc.rs
  - src/ui/file_editor.rs
  - vendor/gpui-base/src/input/editor/lsp/hover.rs
  - vendor/gpui-base/src/input/editor/mod.rs
  - vendor/gpui-base/src/input/base/kind.rs
  - vendor/gpui-base/src/input/base/state.rs
  - vendor/gpui-component/src/input/popovers/hover_popover.rs
---

## 要做什么

Quick Documentation 只能靠鼠标悬停打开，Ctrl+Q 没反应。IntelliJ 里 Ctrl+Q（macOS F1）在光标处的符号上立刻弹出文档，鼠标移动不会关掉它，Esc、点别处或移动光标才关。

## 进度

- 2026-12-04：claim。
- 2026-12-04：完成。
  - gpui-base：`InputBaseState<EditorMode>::show_hover_at(offset, window, cx)` 不等 150 ms 直接请求 hover，并置 `EditorExtras::hover_pinned`。pinned 时鼠标移动不再换 hover（`handle_hover_popover` 直接返回），指针离开编辑器也不清（新的 `InputModeKind::pointer_left` 钩子，EditorMode 里 pinned 就跳过），弹窗的“鼠标移出就关”也跳过（hover_popover.rs）。点别处、失焦、`clear_hover_state` 照旧关闭并清掉 pinned；provider 返回空时也清掉 pinned，鼠标悬停恢复。
  - app：`src/ui/file_editor/quick_doc.rs`。`QuickDocumentation` 动作绑 `ctrl-q`（macOS `f1`）；`follow_quick_doc` 在 state 变化时检查光标，移动就关；Esc 由 `close_quick_doc` 先关文档。
  - 在 Signal 的 DataMessageProcessor.kt 上实测：Ctrl+Q 弹出 `class Recipient(` 和位置，移动鼠标不关，Esc、右方向键、打字都会关。
  - 坑：xdotool 在 Xvfb 里的鼠标移动不会触发编辑器的 hover（master 也一样），所以鼠标悬停只能在真机上看。
  - 没做：IntelliJ 没找到文档时会提示 “No documentation found”，这里什么也不弹。
