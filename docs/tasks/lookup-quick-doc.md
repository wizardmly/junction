---
id: lookup-quick-doc
title: 补全列表里按 Ctrl+Q 看选中项的文档
features: [M7]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/lookup-quick-doc
pr: 663
claimed: 2026-12-18
files: [vendor/gpui-base/src/input/editor/lsp/overlay.rs, vendor/gpui-base/src/input/editor/lsp/hover.rs, vendor/gpui-component/src/input/popovers/completion_menu.rs, vendor/gpui-component/src/input/popovers/hover_popover.rs, src/ui/file_editor/quick_doc.rs, src/ui/file_editor.rs, src/index/service.rs]
---

## 要做什么

AS 里补全列表打开时按 Ctrl+Q，选中项的文档弹在列表旁边，换选中项时跟着换（IntelliJ 的 `lookup.kt`：`LookupPopupContext`
的 `requestFlow` 跟着 `Lookup.elementFlow()`，列表关掉时 `cancelPopupWhenLookupIsClosed`；位置见 `LookupPopupBoundsHandler`：
宽 `lookupDocPopupWidth` = 450，高 min(内容, max(300, 列表高))，先右后左，列表在光标上方时底部对齐）。以前 Junction 在补全列表
打开时按 Ctrl+Q 什么都不显示（只有服务器补全项自带的文档会显示）。

## 进度

### 2026-12-18

- gpui-base：`CompletionMenuState.docs`，`show_completion_docs` 打开（列表关掉时清掉）；`completion_preview(item, range)` 给出
  “填进这一项之后”的文本和这一项的起点（不带 import 之类的附加编辑，行号不变），`insert_completion` 和它共用 `completion_edit`；
  `HoverProvider::completion_documentation`，默认就是 `hover`。
- gpui-component `CompletionMenu`：`docs` 打开时在 render 里对选中项调 `request_doc`（按列表代数和下标只请求一次，新结果到之前
  保留旧的），同样的候选再来一次时不重置选中项；文档弹窗用绝对定位挂在列表旁（`doc_side_right`），去掉了以前窄窗口时竖排并只留第一行的做法。
  `hover_popover::hover_markdown` 给两边共用。
- Junction：`FileEditor::show_quick_doc` 先试 `show_completion_docs`；`IndexProvider::completion_documentation` 调
  `CodeIndex::preview_hover`，它和 `hover` 共用 `hover_in`，但不 `sync_editor_text`、不问语言服务器。
- Xvfb 实测见 FEATURES.md。vendor 里的测试 `the_documentation_goes_right_of_the_lookup_unless_only_left_has_room` 不在根目录 `cargo test` 里跑。
- 发现但没做：`Repo(1).` 的补全里列出了伴生对象的 `MAX`（AS 不在实例上列伴生对象成员），另开任务。
