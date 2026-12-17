---
id: ux-toggle-case-intellij
title: Toggle Case 照 IntelliJ：有大写就转小写、选中单词、保留转义
features: [M9]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-toggle-case-intellij
pr:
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
