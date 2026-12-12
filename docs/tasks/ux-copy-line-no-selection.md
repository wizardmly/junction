---
id: ux-copy-line-no-selection
title: Copy / Cut 没有选区时复制整行，粘贴时插到当前行上方
features: 编辑器 › 剪贴板
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-copy-line-no-selection
pr: 549
claimed: 2026-12-12
files: vendor/gpui-base/src/input/base/state.rs
---

## 要做什么

照 IntelliJ 的 `CopyAction.prepareSelectionToCopy` / `CutAction` / `EditorCopyPasteHelperImpl.pasteTransferable`：编辑器里
没有选区时按 Ctrl+C / Ctrl+X，复制（剪切）光标所在的整行（屏幕行，折叠的代码整段，带换行）；之后没有选区时粘贴这段文字，
插到光标所在行的上方，光标留在原来那行（IntelliJ 默认的 “Paste a line copied with no selection: Entire line above the
caret”）。现在没有选区时 Ctrl+C / Ctrl+X 什么都不做。

## 进度

- 2026-12-12：做完。都在 vendor `src/input/base/state.rs`：`line_copy_ranges`（没有选区、代码编辑器、多行、非密码框时，每个光标的
  `visual_line_range` 加上行尾换行，重叠的合并）、`copy_lines`（拼成剪贴板文字，最后一行没有换行时补一个，记进模块级的
  `LINE_COPY`）。`copy` / `cut` 先走这条路（以前 `is_copyable` 要求有选区，所以没有选区时什么都不做）；`cut` 用
  `replace_text_in_ranges` 一次删掉这些行，可一步撤销。`insert_clipboard` 里剪贴板文字等于 `LINE_COPY` 且没有选区时，插到每个光标
  所在屏幕行的行首（同一行只插一次），光标按插入的长度往后移、留在原来那行。普通复制 / 剪切会清掉 `LINE_COPY`。
  vendor 的测试不在 `cargo test` 里跑，所以用 Linux Xvfb 实测：第 2 行 Ctrl+C、第 4 行 Ctrl+V 插到 `}` 上方且光标还在 `}` 前，
  第 3 行 Ctrl+X 整行剪掉；之后选中文字 Ctrl+C 再粘贴是普通粘贴。
