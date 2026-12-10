---
id: ux-quick-definition-paging
title: 体验：Quick Definition 有多个声明时翻页（← 1/3 →、文件下拉）
features: Quick Definition（Ctrl+Shift+I，macOS ⌘Y）
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-quick-definition-paging
pr: 468
claimed: 2026-12-10
files: src/ui/file_editor/quick_definition.rs
---

## 要做什么

IntelliJ 的 Quick Definition（`ImplementationViewComponent` + `DefinitionSwitcher`）在光标处的符号有多个声明（重载、同名声明）时，弹窗顶上是一个列出各声明位置的下拉框，右边是 Back（◀，←）、“1/3”、Forward（▶，→），循环切换；只有一个时顶上只显示文件名。Junction 现在只显示第一个（FEATURES 记着“没做：多个声明时翻页”）。

- 多个声明时：标题栏换成位置下拉 + ◀ 1/N ▶，←→ 切换（循环），Enter 打开当前这个；
- 一个时保持现在的样子。

## 进度

- 2026-12-10：做完。`src/ui/file_editor/quick_definition.rs`：`quick_definition` 收下 `Nav::Targets` 的全部目标（最多 `MAX_DEFINITIONS` = 20 个），每个一页（`Page`：目标、文件名、目录、只读 `EditorState`、行数）；`open` 在对话框里放当前页的编辑器，多个时标题是 `switcher`（`Button` 下拉 + `as_icons::PLAY_BACK` / `PLAY_FORWARD`，新加的两个图标照 IntelliJ 新 UI 的 `actions/playBack`、`playForward`，`tools/as_icons.py` 生成）。←→ 用 `capture_action(MoveLeft / MoveRight)` 抢在编辑器移光标之前（`capture_key_down` 拦不住，按键先匹配成动作）。`show` 换页并把焦点给新页的编辑器。弹窗位置按窗口宽度夹住，不伸出右边。
