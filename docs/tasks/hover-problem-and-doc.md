---
id: hover-problem-and-doc
title: 悬停时问题提示和 Quick Documentation 合成一个弹窗
features: 1.4
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/hover-problem-and-doc
pr: 763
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
- 问题和文档是一个弹窗：`HoverPopover`（vendor gpui-component，去掉了 `DiagnosticPopover`）按 `DiagnosticPopoverState`（同一处最严重的几个问题、鼠标的位置、修复链接）和 `HoverPopoverState` 画，颜色取新 UI 主题的 `Editor.ToolTip.*`、`ToolTip.Actions.*`。
- 时机：`InputBaseState::handle_mouse_move` 照 `HoverPopupContext.compareTo`：换了问题或名字就收起，过了 `HoverSettings::delay` 再问；问题最多等修复和文档 300 毫秒，语言服务器慢时先出问题。`HoverMotion` 是 IntelliJ 的 `MouseMovementTracker`：鼠标朝弹窗移动时不收起。F2 / Ctrl+F1 的弹窗不带文档，鼠标移动不收起。
- 修复链接：`src/ui/file_editor/hover_fix.rs`，`FileEditor::hover_actions` 给出问题自己的第一个修复；点链接、Alt+Shift+Enter 执行，More actions… 和 Alt+Enter 把光标移到问题上再弹修复列表。
- Settings › Editor › Code Editing：Show quick documentation on hover、Tooltip delay。
- 在 Linux 真实窗口里看过深浅两套；Windows 需真机验证。
- 没做：弹窗右上角的 ⋮ 菜单（Show Quick Fixes / Show Inspection Description）；`ReplaceWith` 的修复见 deprecated-more。
