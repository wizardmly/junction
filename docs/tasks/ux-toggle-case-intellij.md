---
id: ux-toggle-case-intellij
title: Toggle Case 照 IntelliJ：有大写就转小写、选中单词、保留转义
features: [M9]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-toggle-case-intellij
pr: 632
claimed: 2026-12-17
files: [src/domain/line_edit.rs, src/ui/file_editor/editing.rs]
---

## 要做什么

Toggle Case（Ctrl+Shift+U）现在是“有小写字母就转大写，否则转小写”，没选中时只改光标处的单词、不选中。IntelliJ 的 `ToggleCaseAction` 正相反，还有几处不同（测试数据 `platform-tests/testData/editor/multiCaret/EditorToggleCase*.txt`）：

- 文本里有大写字母（和转小写后的不一样）就转小写，否则转大写：`Hello` → `hello`，Junction 现在给 `HELLO`；
- 多光标一起决定方向：任何一个光标的文字有大写，所有光标都转小写；
- 没选中时先选中光标处的单词（`selectWordAtCaret`），转完单词保持选中；
- 字符串里的转义（`VALID_STRING_ESCAPE_TOKEN`，如 `\n`、`\u00e9`）原样保留，不会变成 `\N`。

## 进度

- 2026-12-17：`src/domain/line_edit.rs` 拆成 `toggle_case_range`（选区或光标处的单词）、`toggle_to_lower`（所有光标的文字里有没有大写字母）和 `toggle_case(text, sel, lower, strings)`（`string_escapes` 找出字符串里的 `\x` / `\uXXXX`，原样保留）。`FileEditor::toggle_case` 先对所有光标算一次方向，Java / Kotlin 文件用 `index::nav::comments_and_strings` 取字符串（以 `"` `'` 或模板后半段的 `}` 开头、不是 `"""` 的），再用 `edit_each` 每个光标各做一次。
  - 单测 `toggles_case`：IntelliJ 的 `EditorToggleCase-before/after` 和 `-2` 两组多光标用例、`Hello` → `hello`、转义保留。
  - Xvfb 实测（Tc.kt，`val msg = "Hello\nWorld"`）：光标在 msg 里按 Ctrl+Shift+U 得到选中的 `MSG`；整行选中按一次变成 `val msg = "hello\nworld"`，再按一次 `VAL MSG = "HELLO\nWORLD"`，`\n` 不变。
  - 和 IntelliJ 不同的一处：没选中时转完光标在单词末尾（选区只有一个方向），IntelliJ 光标留在原位置。
