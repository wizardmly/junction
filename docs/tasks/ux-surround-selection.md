---
id: ux-surround-selection
title: 选中文字后输入引号或括号就把它包起来
features: 基本编辑操作；设置（Smart Keys 页）
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-surround-selection
pr: 498
claimed: 2026-12-11
files:
  - vendor/gpui-base/src/input/base/state.rs
  - src/settings.rs
  - src/ui/settings_dialog.rs
  - src/ui/file_editor.rs
---

## 要做什么

AS 里选中一段文字再输入 `(` 或 `"`，会把选区包成 `(…)` / `"…"`（Smart Keys 的 “Surround selection on typing quote or brace”，默认开）。Junction 会把选区替换成这个字符。照 IntelliJ 的 `SelectionQuotingTypedHandler.beforeSelectionRemoved` 实现，并在 Smart Keys 页加开关。

## 进度

- 2026-12-11：完成。
  - vendor 编辑器：`surround_selection_text(selected, typed)`（纯函数，带单元测试 `test_surround_selection_text`）照 IntelliJ 决定包成什么：`(` `[` `{` `<` 配 `)` `]` `}` `>`，`"` `'` `` ` `` 配自己；选区首尾已经是同类的一对（括号对括号、引号对引号，右边那个只在末尾出现一次，同种括号不算）时换掉；`<` 选中 3 个字符以内只由 `<>=!` 组成的比较运算符时照常替换。`surround_target` 只在代码编辑器、单个非空选区、不是输入法组合时用；`replace_text_in_range` 里一次编辑替换，选区放回中间的文字并保持方向，一步撤销。
  - `set_surround_selection`；设置 `DiffSettings::surround_selection`（`diff_surround_selection=`，默认 true），Smart Keys 页加 “Surround selection on typing quote or brace”，`apply_smart_keys` 应用。
  - 测试：全量 988 通过；vendor 的 `test_surround_selection_text`；Linux Xvfb 实测 Main.kt：选中 `return "Hello, $name"` 输 `(` 得 `(return …)`，再输 `"` 又包一层，撤销两次回到原样；选中 `"Hello, $name"` 输 `'` 变 `'Hello, $name'`。
  - 没做：多光标 / 列选择各自包起来、`{` 包好后重新格式化、选中单个引号换整个字符串的引号（IntelliJ 要语法树判断字符串范围）、IntelliJ 的 `shouldSkipReplacementOfQuotesOrBraces` 扩展点（各语言插件的例外）。
