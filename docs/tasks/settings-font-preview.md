---
id: settings-font-preview
title: "Settings › Editor › Font 的预览文字照 IntelliJ"
features: [Settings 对话框结构]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/settings-font-preview
pr: 911
claimed: 2026-12-31
files: [src/ui/settings_dialog.rs, src/ui/font_preview.rs]
---

## 要做什么

Font 页的预览是三行 Rust 代码；IntelliJ 的 `FontPreviewService` 显示产品介绍、常规和粗体的字母数字符号、连字样例。

## 进度

- 2026-12-31：做完。`ui::font_preview::preview` 按 IntelliJ 的 `FontPreviewService` 出样例文字（产品名用 `APP_NAME`），`<bold>` 标记转成粗体范围；预览框用编辑器背景和文字色、固定高度可滚动。Linux Xvfb 实测。没做：IntelliJ 的预览可以编辑、右键恢复，这里只读；Font 页的其余选项（字体、行高、连字）没有。
