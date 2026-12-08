---
id: ux-file-structure-title
title: File Structure 弹窗标题显示文件名
features: [File Structure]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-file-structure-title
pr:
claimed: 2026-12-08
files: [src/ui/workspace/navigation.rs, src/ui/navigate.rs]
---

## 要做什么

IntelliJ 的 File Structure（Ctrl+F12）弹窗标题是当前文件名：`ViewStructureAction` 里 `popup.setTitle(virtualFile.getPresentableName())`。这里标题固定是 “File Structure”，看不出是哪个文件的结构。

## 进度
