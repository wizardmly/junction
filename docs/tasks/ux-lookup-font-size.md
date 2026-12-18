---
id: ux-lookup-font-size
title: 补全弹窗跟随编辑器字号
features: [M9]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-lookup-font-size
pr: 651
claimed: 2026-12-18
files: [vendor/gpui-component/src/input/popovers/completion_menu.rs, vendor/gpui-base/src/input/base/layout.rs, vendor/gpui-base/src/input/base/element.rs, vendor/gpui-base/src/input/base/state.rs]
---

## 要做什么

IntelliJ 的补全弹窗（`LookupCellRenderer`）用编辑器的字体和字号画条目，编辑器字号调大（Alt+Shift+. 或设置页）后补全列表一起变大。
Junction 的补全弹窗一直是固定的小字号（`text_xs`），编辑器字号调大后两者对不上。

## 进度

- 2026-12-18：
  - vendor/gpui-base 的 `LastLayout` 记下编辑器排版时的字号（`font_size`），`InputState::font_size()` 读出来。
  - vendor/gpui-component 的补全弹窗（`completion_menu.rs`）在 `show` 时取编辑器字号存进 `ContextMenuDelegate::font_size`，
    条目用它代替 `text_xs`；列表最大高度按 `字号 / 12` 放大，字大了也显示差不多的行数。没有排版过的编辑器照旧用 `text_xs`。
  - 图标不缩放：IntelliJ 的 `EditorUtil.scaleIconAccordingEditorFont` 只在 registry `editor.scale.completion.icons` 打开时缩放，默认关。
  - Linux Xvfb 实测：Alt+Shift+. 六次（18.5）后补全列表字号和编辑器一样大，再缩回 12.5 后补全列表也回到 12.5。
