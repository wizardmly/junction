---
id: ux-delete-word-line-stops
title: Delete to Word Start / End 照 IntelliJ 停在行首行尾和空白边界
features: [M9]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-delete-word-line-stops
pr: 633
claimed: 2026-12-17
files: [vendor/gpui-base/src/input/base/state.rs]
---

## 要做什么

编辑器里 Ctrl+Delete / Ctrl+Backspace（Delete to Word End / Start）会跨行、跨空白一口气删掉下一个词。IntelliJ 的 `DeleteToWordBoundaryHandler` 用 `EditorActionUtil.getRangeToWordEnd`（`CaretStopPolicy.BOTH`）/ `getRangeToWordStart`（`WORD_START`），两者的行边界都是 `CaretStop.BOTH`（测试数据 `platform-tests/testData/editor/multiCaret/EditorDeleteToWord*.txt`）：

- 光标在行尾按 Ctrl+Delete 只删换行（`text|` + `other` → `text|other`），以前连下一行的词一起删；
- 光标在行首按 Ctrl+Backspace 只删换行，以前连上一行的最后一个词一起删；
- Ctrl+Backspace 最多删到本行行首（`x` / `  |b` → `x` / `|b`）；
- Ctrl+Delete 在空白上只删到下一个词的开头（IDEA-211756：`foo|   bar` → `foo|bar`），以前连 `bar` 一起删；不在行尾时最多删到行尾。

只改代码编辑器（单行输入框等照旧）。

## 进度

- 2026-12-17：vendor `InputBaseState::delete_next_word` / `delete_previous_word` 在原来找到的词边界上再过一遍新加的 `word_delete_line_stops`（只对多行输入）：往后删时光标在行尾（CRLF 的 `\r` 前也算）只删换行，光标后面是空格 / Tab 时只删到这段空白结束，否则最多删到行尾；往前删时光标在行首只删换行（`\r\n` 一起），否则最多删到行首。有选区时照旧只删选区（`delete_selections` 本来就这样）。
  - 先用临时单测在 vendor 里探了各种位置的删除结果，和 IntelliJ 的 `CaretStopPolicy`（`BOTH` / `WORD_START`，行边界 `BOTH`）逐个对照，不一致的只有跨行和空白这几种；标点、驼峰、引号等其余情况本来就一致或没动。
  - 单测 `test_word_deletes_stop_at_lines_and_blanks`。vendor 单测与 master 相同（8 个已有失败），`cargo test` 全过。
  - Xvfb 实测（Tc.kt）：`fun main() {|` 按 Ctrl+Delete 得到 `fun main() {    val msg = …`；`    |println(msg)` 按 Ctrl+Backspace 删掉缩进，再按一次接到上一行末尾。
  - 没做：IntelliJ 对引号字符串的特殊停靠（`handleQuoted`）、CamelHumps 设置。
