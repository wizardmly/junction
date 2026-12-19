---
id: nav-unfold-target-line
title: 导航到被折叠的声明时展开它（IntelliJ 的 unfoldCurrentLine）
features: [M9]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/nav-unfold-target-line
pr: 680
claimed: 2026-12-19
files: [src/ui/file_editor.rs, vendor/gpui-base/src/input/base/state.rs]
---

## 要做什么

IntelliJ 的 `OpenFileDescriptor.navigateInEditor` 在滚动后调 `unfoldCurrentLine`：展开和目标行范围相交（两端算在内）的所有折叠。Junction 只在光标落进折叠的隐藏文本里时展开（`follow_folds`），所以 Ctrl+B 跳到方法体折成 `{...}` 的函数、跳到类体折起来的类时，折叠还关着。导航（`FileEditor::navigate_to`）也照 IntelliJ 展开碰到目标行的折叠。

## 进度

### 2026-12-19

- 认领。
- 做完。
  - vendor `InputBaseState::unfold_line(line)`：有占位符的折叠（`{...}`、import、注释等）按 `collapsed_span` 和这一行的起止 offset 相交（两端算在内，同 IntelliJ 的 `TextRange.intersects`）就展开；没有占位符的折叠首尾两行本来就看得见，只有行在它里面时才展开。
  - `FileEditor::navigate_to` 放好光标后调它，再交给布局时滚动（#679），所以滚动按展开后的显示行算。`go_to`（Back / Forward、会话恢复、调试暂停）不展开。
  - 测试：vendor `test_unfold_line_opens_folds_touching_it`（在 `vendor/gpui-base` 下 `cargo test --offline --lib unfold`）。
  - 测过：`cargo test` 1131 通过，release 构建 11 个警告（和 master 一样）；Linux Xvfb nowinandroid 实测见 FEATURES.md 默认折叠一行。
