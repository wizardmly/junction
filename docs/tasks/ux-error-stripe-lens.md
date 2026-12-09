---
id: ux-error-stripe-lens
title: 体验：鼠标停在 error stripe 上时预览那一段代码（IntelliJ 的 code lens）
features: "编辑器 error stripe"
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-error-stripe-lens
pr: 448
claimed: 2026-12-09
files:
  - src/ui/file_editor/error_stripe.rs
  - src/ui/file_editor/stripe_lens.rs
---

## 要做什么

IntelliJ 鼠标在编辑器右侧的 error stripe 上移动时，如果指着的那一行不在当前视口里，就在标记条左边弹出那一段代码的预览（`EditorMarkupModelImpl.showToolTipByMouseMove` → `EditorFragmentRenderer`）：上下各 5 行（`PREVIEW_LINES`），带行号和语法高亮，宽度和编辑器一样，竖直方向对着鼠标；那几行里的错误 / 警告描述画在行尾的黄色圆角框里。第一次出现延迟 300ms，之后跟着鼠标走；指着的行在视口里时照旧显示标记的提示。Settings › Editor › General › Appearance › Code Assistance 里的 “Show code lens on scrollbar hover”（`UISettings.showEditorToolTip`，默认开）可关。

## 进度

- 2026-12-09：做完。新模块 `ui/file_editor/stripe_lens.rs`：`StripeLens`（目标行和鼠标 y、是否已显示、300ms 的定时任务、缓存的预览内容和按语言缓存的 `SyntaxHighlighter`），`FileEditor::stripe_hover` / `hide_stripe_lens` / `render_stripe_lens`；`preview_range`（上下各 `PREVIEW_LINES` = 5 行，夹在文件内）和 `clip_styles`（把整段的高亮切到每一行）有单元测试。`error_stripe.rs` 的标记区加 `on_mouse_move`（按比例算行，不吸附标记，和 IntelliJ 的 `yPositionToOffset` 一样）和 `on_hover(false)` 收起；lens 激活时不渲染各标记的提示格子，等于 IntelliJ 显示 lens 时不显示标记提示。可见判断用 `visible_row_range` 和 `display_row_of_line`（折叠、软换行算进去）。文本一改就收起（`InputEvent::Change`）。设置 `DiffSettings::show_code_lens`（键 `diff_show_code_lens`，默认开），Settings › Editor › General › Appearance 加 “Code Assistance” 一节和复选框。
  - 坑：预览是把这 11 行单独交给 tree-sitter 着色的（没有复用编辑器自己的高亮），块注释、多行字符串从预览上面开始时颜色会不对；编辑器的语义着色（字段、调用）也没有。
  - 顺带发现：nowinandroid 的 Scrollbar.kt 第 204 行 `thumb: @Composable () -> Unit,` 被报 “Unexpected tokens: ->”，AS 不报，是 Kotlin 语法检查的误报，下一轮单独修。
- 2026-12-09：CI 上 `git::rebase::tests::squashes_drops_and_rewords` 偶尔失败（提交信息变成 “first”）。原因：`git::rebase::temp_file` 的文件名只带进程号，并行的 `todo_amends_new_messages_after_squash_groups` 同时写同一个 `msg-0` 文件，覆盖了这个测试要用的 reword 信息。改成每次调用加一个原子计数器，文件名不再重复。
