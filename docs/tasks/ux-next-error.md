---
id: ux-next-error
title: Next / Previous Highlighted Error（F2 / Shift+F2）
features: [Next / Previous Highlighted Error]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-next-error
pr: 384
claimed: 2026-12-06
files: [src/domain/goto_error.rs, src/ui/file_editor/goto_error.rs, src/ui/file_editor.rs, src/ui/workspace/search.rs, vendor/gpui-base/src/input/base/state.rs]
---

## 要做什么

IntelliJ / Android Studio 的 F2 / Shift+F2（`GotoNextError` / `GotoPreviousError`）：光标跳到下一个 / 上一个高亮的问题并显示它的说明。Junction 没有这两个动作。

## 进度

- 2026-12-06：`domain::goto_error::target(problems, caret, forward)` 照 IntelliJ `GotoNextErrorHandler` 选目标：向前取光标之后最近的开头（光标正好在某个问题开头时跳到下一个），没有就绕回第一个；向后对称；`DaemonCodeAnalyzerSettings.NEXT_ERROR_ACTION_GOES_TO_ERRORS_FIRST` 默认开，所以有错误时只在错误间跳，没有错误才跳警告。单元测试两个。`ui/file_editor/goto_error.rs`：动作 `GotoNextError` / `GotoPreviousError`（`bindings(CONTEXT)` 绑 F2 / Shift+F2，`file_editor::init` 里一行），`FileEditor::goto_error` 用 `problems()` 算目标、`go_to` 过去，再用 `DiagnosticSet::for_offset` 找到那条诊断、`present_diagnostic` 在原地弹出说明（和鼠标悬停同一个弹窗）；`error_popup_at` 记下光标位置，`follow_error_popup`（挂在 `observe(&state)` 里）在光标移开时 `clear_diagnostic_popover`。没有问题时 `hint` “No errors found in this file”。Find Action 里加了两条。
- 2026-12-06：顺带修 `FileEditor::center_line`：原来用行号 × 行高算滚动位置、用 `visible_row_range`（按缓冲区行）判断是否可见，文件开头有折起的 import / 版权头时会滚过头，目标行落在视口上方（Ctrl+G 到 76 行时顶上是 80 行）。vendor 的 `InputState` 加 `display_row_of_line`（`DisplayMap::buffer_line_to_display_row`，算上折叠和软换行），`center_line` 改按显示行和视口高度（`input_bounds`）算。nowinandroid 实测：InterestsViewModel.kt 第 76 行加一行语法错误，F2 从文件头跳到 76 行并居中、弹出 “Unexpected tokens”，按 ↓ 弹窗收起，Ctrl+End 后 Shift+F2 跳回。
- 没做：IntelliJ 跳到折起区域里的问题时会先展开（这里依赖已有的“光标进折叠区自动展开”）；Settings 里 “Go to high priority problems first” 的开关；Navigate 菜单里的菜单项。
