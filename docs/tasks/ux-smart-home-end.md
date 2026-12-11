---
id: ux-smart-home-end
title: Home 先到行首第一个非空字符，End 先停在行尾空白前
features: 基本编辑操作
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-smart-home-end
pr: 496
claimed: 2026-12-11
files:
  - vendor/gpui-base/src/input/base/state.rs
  - vendor/gpui-base/src/input/base/movement.rs
---

## 要做什么

AS 里 Home 先跳到行首第一个非空白字符，再按一次才到第 0 列（Smart Keys 的 “Home moves caret to first non-whitespace character”，默认开）；End 先停在行尾空白前，再按一次才到真正的行尾。Junction 的编辑器 Home 直接到第 0 列、End 直接到行尾，缩进的代码里每次都要多按方向键。照 IntelliJ 的 `EditorActionUtil.moveCaretToLineStart` / `moveCaretToLineEnd` 改。

## 进度

- 2026-12-11：完成。
  - vendor 编辑器 `smart_start_of_line_at` / `smart_end_of_line_at`（`state.rs`），Home / Shift+Home 和 End / Shift+End 在代码编辑器里用它们，单行输入框和普通文本框照旧。
  - Home 照 `EditorActionUtil.moveCaretToLineStart`：光标在第一个非空白字符后面时跳到它前面，否则到第 0 列；已经在第 0 列时跳到这一行的文字前面，空行（或只有空白的行）则跳到上面最近一行有文字的缩进（不超过本行长度）。软换行的续行先到续行开头；折叠占位后面的光标按这一行显示出来的开头算（软换行和折叠只按代码推，没实测）。
  - End 照 `moveCaretToLineEnd(ignoreTrailingWhitespace = true)`：行尾有空白时先停在空白前（光标在空白里也是），已经在那里时才到真正的行尾；空白跨过软换行时直接到行尾。
  - 测试：vendor 的 `test_smart_home_and_end`；Linux Xvfb 实测 Main.kt 缩进行：Home 到 `return` 前，再按到第 0 列；行尾加两个空格后 End 先停在空格前，再按到行尾。
  - 没做：Smart Keys 设置页（“Home moves caret to first non-whitespace character” 的开关），按 IntelliJ 默认开。
