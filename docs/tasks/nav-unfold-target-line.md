---
id: nav-unfold-target-line
title: 导航到被折叠的声明时展开它（IntelliJ 的 unfoldCurrentLine）
features: [M9]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/nav-unfold-target-line
pr:
claimed: 2026-12-19
files: [src/ui/file_editor.rs, vendor/gpui-base/src/input/base/state.rs]
---

## 要做什么

IntelliJ 的 `OpenFileDescriptor.navigateInEditor` 在滚动后调 `unfoldCurrentLine`：展开和目标行范围相交（两端算在内）的所有折叠。Junction 只在光标落进折叠的隐藏文本里时展开（`follow_folds`），所以 Ctrl+B 跳到方法体折成 `{...}` 的函数、跳到类体折起来的类时，折叠还关着。导航（`FileEditor::navigate_to`）也照 IntelliJ 展开碰到目标行的折叠。

## 进度

### 2026-12-19

- 认领。
