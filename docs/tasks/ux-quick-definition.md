---
id: ux-quick-definition
title: Quick Definition（Ctrl+Shift+I / ⌘Y）
features: [Quick Definition]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-quick-definition
pr: 372
claimed: 2026-12-06
files: [src/ui/file_editor/quick_definition.rs, src/ui/file_editor.rs, src/ui/workspace/search.rs, src/ui/dialogs/about.rs]
---

## 要做什么

IntelliJ / Android Studio 的 Quick Definition（Ctrl+Shift+I，macOS ⌥Space / ⌘Y）：不离开当前文件，在光标下方弹出光标处符号的声明源码；Enter 打开源码（Edit Source），Esc 关闭。Junction 没有。

## 进度

- 2026-12-06：新模块 `src/ui/file_editor/quick_definition.rs`。`FileEditor::quick_definition` 用 `CodeIndex::go_to` 解析声明（光标就在声明上时用它自己），读目标文件（当前文件用编辑器里的文本），从索引符号取 `end_line`，`snippet` 截出声明所在的行：连同上面的注解、文档注释，最多 60 行，去掉公共缩进。弹窗是 `open_dialog`（680px 宽、不变暗、在光标下方），标题是粗体文件名加灰色目录，内容是只读、带语法高亮的 `EditorState`；只读编辑器会吞掉 Enter，所以外层 div 用 `capture_key_down` 把 Enter 转成打开源码（`FileEditorEvent::Navigate`）。`file_editor.rs` 只加了模块、动作、快捷键（Ctrl+Shift+I，macOS ⌘Y；编辑器上下文里的绑定优先于 vendor inspector 的全局 Ctrl+Shift+I）和 `on_action`；Find Action（Code 组）和快捷键表加了条目。nowinandroid 实测：InterestsViewModel.kt 里参数类型 `UserDataRepository` 上弹出整个接口，`setTopicIdFollowed` 上弹出文档注释和函数声明，Enter 跳到 UserDataRepository.kt 对应行。没做：多个声明时的翻页（IntelliJ 的弹窗可左右切换）、库源码 / 反编译类。
