---
id: hover-problem-and-doc
title: 悬停时问题提示和 Quick Documentation 合成一个弹窗
features: 1.4
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/hover-problem-and-doc
pr:
claimed: 2026-12-25
files: vendor/gpui-component/src/input/popovers, vendor/gpui-base/src/input/editor/lsp/hover.rs, src/ui/file_editor/hover_fix.rs
---

## 要做什么

鼠标停在有问题的名字上时，问题提示和文档各弹一个，叠在一起，挡住文档最后几行。照 IntelliJ（`EditorMouseHoverPopupManager`、`EditorHoverInfo`、`LineTooltipRenderer`、`DaemonTooltipWithActionRenderer`）改成一个弹窗：

- 问题在上（普通提示的底色和文字，不按严重程度染色），文档在下；弹在名字下面，放不下才到上面；
- 问题有快速修复时，下面一行是第一个修复的链接（Alt+Shift+Enter）和 “More actions…”（Alt+Enter）；
- 停 500 毫秒才弹（Settings 的 Tooltip delay），Settings 里能关掉悬停文档。

## 进度

### 2026-12-25

- 认领。
