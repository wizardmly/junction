---
id: ux-editor-menu-run-test
title: 编辑器右键菜单在测试里有 Run / Debug
features: [编辑器右键菜单按 AS 现在的排法]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-editor-menu-run-test
pr: 413
claimed: 2026-12-07
files: [src/ui/file_editor.rs, vendor/gpui-base/src/input/base/mod.rs, vendor/gpui-base/src/input/base/state.rs]
---

## 要做什么

AS 在测试文件里右键，Generate… 下面有 IntelliJ 的运行组：“Run 'ExampleUnitTest.addition_isCorrect'  Ctrl+Shift+F10”、“Debug '…'  Ctrl+Shift+F9”。这里只有 gutter 图标和快捷键能跑测试，右键菜单里没有。

## 进度

- 2026-12-07：右键菜单在 Generate… 后面按光标行找测试（`testing::test_at`），找到就加 Run / Debug 两项，分别发 `RunTestAtCaret`、`DebugTestAtCaret`（快捷键自动显示）。坑：菜单是在输入框自己更新的时候建的（`handle_right_click_menu` 的 `defer_in`），这时读 `InputState` 会 panic（“cannot read … while it is already being updated”），所以在 vendor 的 `InputContextMenuCapabilities` 加了 `cursor_line` / `caret_line()`，右键把光标挪过去之后随菜单一起传出来。Linux 实测：光标在类那一行，右键测试方法那一行，菜单显示 “Run 'UserNewsResourceTest.userNews…'  Ctrl+Shift+F10” 和 Debug，不再崩。没做：Run with Coverage、Modify Run Configuration…。
