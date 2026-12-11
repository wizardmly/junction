---
id: ux-smart-end-blank-line
title: 空行按 End 把光标放到缩进位置（Smart Keys › End on blank line moves caret to indent position）
features: docs/FEATURES.md 第 9 节 Smart Keys 页、第 49 节
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-smart-end-blank-line
pr: 504
claimed: 2026-12-11
files: vendor/gpui-base/src/input/base/state.rs, vendor/gpui-base/src/input/base/movement.rs, src/settings.rs, src/ui/settings_dialog.rs, src/ui/file_editor.rs, docs/FEATURES.md
---

## 要做什么

照 IntelliJ 的 `EndHandler`（`CodeInsightSettings.SMART_END_ACTION`，默认开）：光标所在行只有空白时按 End，把这行的空白换成这一行该有的缩进，光标放到缩进末尾。Smart Keys 页加 “End on blank line moves caret to indent position”。

## 进度

- 2026-12-11：做完。
  - vendor：从 `unindent_on_backspace` 里抽出 `proper_indent(row, rest)`（“这一行该有的缩进”，没有语言配置时 `None`，同 IntelliJ 纯文本没有 `getLineIndent`）；`end_on_blank_line()` 判断条件照 `EndHandler`（光标不在文档末尾、这行只有空白），`movement.rs` 的 `end()` 先走它：缩进不同就替换（一步撤销），然后把光标放到缩进末尾。字段 `smart_end`、`set_smart_end`。
  - 设置：`DiffSettings::smart_end`（`diff_smart_end`，默认开），Smart Keys 页 Home 下面一行；`apply_smart_keys` 调 `set_smart_end`。
  - 测试：全量 991 个通过；vendor `test_end_on_blank_line`（5 种情况）和 unindent / smart_home / insert_pair_brace 一起 4 个测试通过；release 构建 11 个警告；Linux Xvfb 实测 Main.kt：`main` 里新开一行、删掉缩进后按 End，光标到第 4 列，输入的 `x` 对齐上一行。
