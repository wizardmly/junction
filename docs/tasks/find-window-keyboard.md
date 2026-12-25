---
id: find-window-keyboard
title: Find 窗口用键盘操作；文件被改写时就地更新；撤销的步子
features: "Find Usages（Alt+F7）"
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/find-window-keyboard
pr: 770
claimed: 2026-12-25
files: src/ui/find_view.rs、src/domain/tree_keys.rs（新）、src/ui/workspace/files.rs、src/ui/workspace/search.rs、src/ui/workspace/mod.rs
---

## 要做什么

Find Usages 出结果后，IntelliJ 激活 Find 窗口（`UsageViewManagerImpl.showToolWindow(true)`），选中第一行：
方向键移动，左右键展开收起，Enter / F4 打开，单击只选中（预览在右边，`isAutoScrollToSource` 默认关）。
我们的焦点留在编辑器，Find 窗口不能用键盘选，单击就跳走。

## 进度

### 2026-12-25

- 认领。
- 键盘：`domain/tree_keys.rs` 的 `tree_move`（按行的深度和展开状态算出选哪行 / 展开收起哪行，别的树也能用）；`FindView` 有了自己的 `FocusHandle` 和滚动句柄，`on_key`、`menu`；`show_find_window` 把焦点放进去，从弹窗打开时改 `popup_opener`，免得弹窗关闭时又把焦点还给编辑器。`JumpToSource`（F4）绑在 workspace 上，焦点在别的工具窗口时 `propagate`，由那个窗口的 `on_key_down` 处理。
- Exclude / Include / Remove：`FindTab::excluded`、`removed` 存结果的下标（以前存路径 + 行，分不出分组），`results_under` 给出一行代表的结果。`run_text` 重新搜索时按（路径，行文字）带回划掉的。
- Replace in Files：Tab 在两个框之间走；`replace_all` 涉及两个以上文件先确认。
- 实测 Alt+Enter 替换后焦点跑到编辑器，原因是 `files_changed` 重建了编辑器：改成 `FileEditor::take_from_disk` / `reload_from_disk`（`git::diff::follow_offset` 算光标的新位置），`sync_with_disk` 也用它，分屏的另一组也同步。Rename 的整体撤销 / 重做走 `files_rewritten(.., undoable: false)`，清掉历史，否则再按 Ctrl+Z 会只在这个文件里重做一半。`go_to` 会抢焦点，只想放光标用 `put_caret`。
- 撤销：vendor/gpui-base 加了 `edit_range`（不先选中，撤销后光标回原处）、`undo_depth` / `join_undo_since`（把几步并成一步，改名用），选中后打字的第一下不再单独成步。改了上游测试 `test_undo_manager_selected_replacement_is_atomic` 的预期：IntelliJ 的 `CommandMerger.canMergeGroup` 只看 groupId，打字都是同一个文档，会合并。
- 剩下：Find 窗口的速度搜索；窗口在前台时外部程序（例如另一个终端里的 AI agent）改了文件，要切换窗口才更新，IntelliJ 有后台刷新；Java 接口方法改名没有带上 `new Listener() {}` 里的实现（mproj 的 `onTopic`，要先查是不是索引认不出继承来的内部类）。
