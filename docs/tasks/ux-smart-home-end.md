---
id: ux-smart-home-end
title: Home 先到行首第一个非空字符，End 先停在行尾空白前
features: 基本编辑操作
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-smart-home-end
pr:
claimed: 2026-12-11
files:
  - vendor/gpui-base/src/input/base/state.rs
  - vendor/gpui-base/src/input/base/movement.rs
---

## 要做什么

AS 里 Home 先跳到行首第一个非空白字符，再按一次才到第 0 列（Smart Keys 的 “Home moves caret to first non-whitespace character”，默认开）；End 先停在行尾空白前，再按一次才到真正的行尾。Junction 的编辑器 Home 直接到第 0 列、End 直接到行尾，缩进的代码里每次都要多按方向键。照 IntelliJ 的 `EditorActionUtil.moveCaretToLineStart` / `moveCaretToLineEnd` 改。

## 进度

