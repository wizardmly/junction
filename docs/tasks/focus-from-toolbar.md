---
id: focus-from-toolbar
title: 主菜单、分支弹窗关掉后，点工具栏空白处后，键盘还在编辑器
features: "窗口与布局：工具窗口"
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/focus-from-toolbar
pr:
claimed: 2026-12-25
files: src/ui/workspace/mod.rs、src/ui/workspace/chrome.rs、src/ui/workspace/panels.rs、src/ui/workspace/tabs.rs
---

## 要做什么

接着 focus-back-to-editor：主菜单（☰）、分支弹窗按 Escape 关掉后，打字还是进不了编辑器；
点一下顶栏、侧边条、状态栏的空白处也会丢焦点。IntelliJ 里这些都不影响编辑器的焦点。

## 进度

### 2026-12-25

- 认领。
