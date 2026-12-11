---
id: ux-unindent-on-backspace
title: 缩进里按 Backspace 一次退到该在的位置（Unindent on Backspace）
features: 基本编辑操作；设置（Smart Keys 页）
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-unindent-on-backspace
pr: 500
claimed: 2026-12-11
files:
  - vendor/gpui-base/src/input/base/state.rs
  - vendor/gpui-component/src/input/mod.rs
  - src/settings.rs
  - src/ui/settings_dialog.rs
  - src/ui/file_editor.rs
---

## 要做什么

AS 里光标在一行的缩进里按 Backspace，会一次退到这一行该在的缩进位置；已经在那里时直接接到上一行末尾（比如回车后后悔了，空行上按一下就回去）。这是 Smart Keys 的 “Unindent on Backspace:”，默认 To proper indent position。Junction 一次只删一个空格。照 IntelliJ 的 `SmartIndentingBackspaceHandler` / `SimpleIndentingBackspaceHandler` 实现，Smart Keys 页加下拉。

## 进度

- 2026-12-11：完成。
  - vendor 编辑器：`SmartBackspace { Off, Indent, AutoIndent }`（默认 AutoIndent）、`set_smart_backspace`；`unindent_on_backspace` 在代码编辑器、单光标、没有选区、不是列选择、光标前只有空白时给出要替换的范围和新文字，`backspace` 先试它（一次编辑、一步撤销）。
    - Indent：退到 `(列 - 1) / 缩进 * 缩进`（IntelliJ 的 `getBackspaceUnindentPosition`），Tab 字符按宽度算，跨过 Tab 时补空格。
    - AutoIndent：照 `SmartIndentingBackspaceHandler`：整段缩进（含光标后的空白）比该有的缩进宽就换成它；否则第一行删到行首，上一行空白时删掉上一行、这一行用该有的缩进，不然接到上一行去掉行尾空白的末尾，中间放 IntelliJ `getJoinedLinesSpacing` 的近似（这一行没文字或挨着括号、`.`、`,`、`;` 时不留，否则一个空格）。
    - “该有的缩进”是近似（IntelliJ 问格式化器）：上面最近一行有文字的行的缩进；那一行在代码里留着没关的 `(` `[` `{`，或语言的 increase_indent 规则匹配，多一级；这一行以 `.` / `?.` 开头而上一行不是时多一级（调用链续行）；这一行以 `}` `)` `]` 开头或匹配 decrease_indent 规则少一级。
  - `vendor/gpui-component` 导出 `SmartBackspace`。设置 `BackspaceUnindent { Off, Indent, Proper }`（`diff_unindent_on_backspace=off|indent|proper`，默认 proper），Smart Keys 页 Enter 组下面加 “Unindent on Backspace:” 下拉（Disabled / To nearest indent position / To proper indent position，IntelliJ 的文字），`apply_smart_keys` 应用。
  - 测试：vendor 的 `test_unindent_on_backspace`（14 种情况）和其他 auto_close / tab_out / smart_home / surround 测试；全量测试 988 个通过；Linux Xvfb 实测 Main.kt：`{` 行尾回车后 Backspace 回到 `{` 后面；8 格缩进的 `return` 前 Backspace 退到 4 格，再按接到上一行（中间一个空格）；Smart Keys 页的下拉显示正常。
  - 坑：vendor 测试的 `setup_cursors` 会吃掉完全空的行，测“上一行是空行”要用只有空格的行。
  - 没做：格式化器级别的缩进（Kotlin / Java 的续行缩进规则、when 分支等），IntelliJ 的 `SmartBackspaceDisabler` / 各语言的 `BackspaceModeOverride`（只有 Shell 有）。
