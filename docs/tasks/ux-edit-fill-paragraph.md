---
id: ux-edit-fill-paragraph
title: Edit 菜单加 Fill Paragraph（照 IntelliJ，纯文本文件）
features: 自定义标题栏（Edit 菜单）
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-edit-fill-paragraph
pr: 487
claimed: 2026-12-10
files: src/domain/fill_paragraph.rs（新）, src/domain/mod.rs（一行）, src/ui/file_editor/editing.rs, src/ui/file_editor.rs（一行）, src/ui/workspace/menu.rs（一行）, src/ui/keymap.rs（一行）
---

## 要做什么

AS 的 Edit 菜单在 Duplicate Line or Selection 和 Sort Lines 之间有 Fill Paragraph（`FillParagraphAction`），Junction 没有。平台里只有 `ParagraphFillHandler`（纯文本文件）和 Markdown 插件的实现，Kotlin / Java 里它不起作用。

照 `ParagraphFillHandler.performOnElement` 和 `LineWrappingUtil.doWrapLongLinesIfNecessary`：

- 段落：从光标所在行往上、往下各到空行为止；从首行第一个非空白字符开始。光标在空行上时不动。
- 每行去掉首尾空白，非空的用一个空格连起来。
- 超过右边距（Code Style › Hard wrap at）的行在右边距之前最后一个空格处折开，像按 Enter 一样续行保持缩进；右边距前没有空格时不折；缩进不比留下的部分短时不折。

## 进度

- 2026-12-10：
  - `domain::fill_paragraph::fill_paragraph(text, caret, margin)`，单测三个（粘合和折行、缩进和长词、空行和已经填好的段落什么也不做）。Tab 按 4 列算宽度。折行处的空格去掉。光标放到段首。
  - `editing.rs` 的 `FillParagraph` 动作只在 `.txt` 和没有扩展名的文件里生效，右边距取 `Settings.code_style.hard_wrap`；`file_editor.rs` 注册；Edit 菜单 Duplicate Line or Selection 后面；Keymap 页 Editor Actions 里（IntelliJ id `FillParagraph`，没有默认键）。
  - `cargo test` 978 个全过。Linux 实测（Xvfb）：notes.txt 里三行的段落（第一行超过 120 列）在第 4 行执行，合成两行，第一行在 120 列以内的 `does` 后折开，光标到段首。
  - 没做：Markdown 的 Fill Paragraph（`MarkdownParagraphFillHandler`）；别的文件类型里菜单项没有置灰（执行时什么也不做）。
