---
id: ux-error-description
title: Show Error Description（Ctrl+F1）
features: [Next / Previous Highlighted Error]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-error-description
pr: 385
claimed: 2026-12-06
files: [src/ui/file_editor/goto_error.rs, src/ui/file_editor.rs, src/ui/workspace/search.rs]
---

## 要做什么

IntelliJ 的 Show Error Description（`ShowErrorDescription`，默认 keymap Ctrl+F1，macOS ⌘F1）：不用鼠标，在光标处弹出那个问题的说明。ux-next-error（#384）已经有了 F2 跳过去后弹说明的机制，这里复用。

## 进度

- 2026-12-06：`goto_error.rs` 加动作 `ShowErrorDescription`（`secondary-f1`），`FileEditor::show_error_description`：取光标 offset 处的诊断（`DiagnosticSet::for_offset`），没有就取前一个字符处的（光标停在问题末尾时，同 IntelliJ `findHighlightByOffset` 含右端），`present_diagnostic` 弹出，记下 `error_popup_at`，光标移开时由 `follow_error_popup` 收起；光标处没有问题时什么也不做（IntelliJ 也不提示）。`goto_error` 改成跳过去后调它。Find Action 加 “Show Error Description”。nowinandroid 实测：76 行语法错误上按 Ctrl+F1 弹出 “Unexpected tokens: val = (((”，按 ↑ 收起，在没有问题的 75 行按 Ctrl+F1 不弹。
- 测试时的坑：Xvfb 重启后没有窗口管理器时 X 的输入焦点是 root，要先在应用窗口里点一下，按键才进得去（不是应用的问题）。
- 没做：IntelliJ 再按一次 Ctrl+F1 展开更长的说明（我们的问题只有一行说明）。
