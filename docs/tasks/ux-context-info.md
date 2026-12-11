---
id: ux-context-info
title: 编辑器 Context Info（Alt+Q）
features: 编辑器 › 导航与提示
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-context-info
pr:
claimed: 2026-12-11
files: src/index/context_info.rs, src/ui/file_editor/context_info.rs, src/ui/file_editor.rs, src/ui/keymap.rs, docs/FEATURES.md
---

## 要做什么

照 IntelliJ 的 `ShowContainerInfoHandler`（View › Context Info，Alt+Q，macOS ⌃⇧Q）：光标所在的类 / 方法的声明行滚出视口上沿时，按 Alt+Q 在编辑器顶部浮出它的声明头（从注解到 `{`，带行号），再按一次换外面一层；动光标、滚动、改字、按 Esc 时消失。

## 进度
