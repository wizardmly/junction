---
id: ux-copy-line-no-selection
title: Copy / Cut 没有选区时复制整行，粘贴时插到当前行上方
features: 编辑器 › 剪贴板
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-copy-line-no-selection
pr:
claimed: 2026-12-12
files: vendor/gpui-base/src/input/base/state.rs
---

## 要做什么

照 IntelliJ 的 `CopyAction.prepareSelectionToCopy` / `CutAction` / `EditorCopyPasteHelperImpl.pasteTransferable`：编辑器里
没有选区时按 Ctrl+C / Ctrl+X，复制（剪切）光标所在的整行（屏幕行，折叠的代码整段，带换行）；之后没有选区时粘贴这段文字，
插到光标所在行的上方，光标留在原来那行（IntelliJ 默认的 “Paste a line copied with no selection: Entire line above the
caret”）。现在没有选区时 Ctrl+C 往剪贴板写了空字符串，把原来的内容冲掉了。

## 进度
