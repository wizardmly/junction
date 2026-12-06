---
id: ux-editor-header
title: 去掉编辑器上方 AS 没有的标题栏
features: [编辑器上方没有标题栏]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-editor-header
pr: 389
claimed: 2026-12-06
files: [src/ui/file_editor.rs]
---

## 要做什么

复刻体验走查发现：每个文本编辑器上方都有一条 Android Studio 没有的栏，显示文件路径、未保存圆点、read-only、“N changes”、保存按钮（✓）和 Show Diff 按钮，占一行高度，也让编辑器看起来不像 AS。AS 里这些信息分别在标签（文件名、修改标记）、状态栏（路径面包屑、只读锁）、右键 Git 菜单（Show Diff）里。

## 进度

- 2026-12-06：`FileEditor::render` 里的栏只在图片文件时显示（AS 图片编辑器的工具栏：图标、标题、尺寸信息、Zoom In / Zoom Out / Actual Size / Fit）；vector drawable 只显示一行右对齐的 Code / Split / Design 按钮；其他文件没有这条栏。历史版本编辑器的版本号已经在标签标题里（`name [abcd1234]`，见 `tabs.rs` `tab_title`），不会丢。
- 实测（nowinandroid）：打开 Kotlin 文件编辑器直接从第一行开始；打开 .png 仍有缩放工具栏；打开 vector drawable 右上角有 Code / Split / Design。
