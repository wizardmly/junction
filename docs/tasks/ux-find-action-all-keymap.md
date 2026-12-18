---
id: ux-find-action-all-keymap
title: Find Action 列出 Keymap 页的全部动作
features: [M9]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-find-action-all-keymap
pr:
claimed: 2026-12-18
files: [src/ui/workspace/menu.rs, src/ui/workspace/search.rs]
---

## 要做什么

IntelliJ 的 Find Action（Ctrl+Shift+A）能搜到 Keymap 里的所有动作。Junction 只列了 Editor Actions 组和设了缩写的动作，
Edit 菜单组（Copy Reference、Paste as Plain Text、Paste from History…）、Find 组（Next Occurrence of the Word at Caret）等都搜不到。
改成 Keymap 页的动作都列出来：工作区动作随时可用，编辑器动作要有打开的编辑器，只在特定视图里有效的（Commit、Log）不列；同名去重。

## 进度
