---
id: ux-error-stripe-lens
title: 体验：鼠标停在 error stripe 上时预览那一段代码（IntelliJ 的 code lens）
features: "编辑器 error stripe"
status: claimed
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
