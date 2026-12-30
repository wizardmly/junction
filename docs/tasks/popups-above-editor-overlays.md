---
id: popups-above-editor-overlays
title: 吸顶行和行号栏图标盖在“在文件中查找”等弹窗上面
features: [M8]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/popups-above-editor-overlays
pr:
claimed: 2026-12-30
files: [src/ui/workspace/search.rs, src/ui/find_bar.rs]
---

## 要做什么

编辑器往下滚出现吸顶行时按 Ctrl+Shift+F，吸顶行画在弹窗上面，挡住搜索框。行号栏图标、拼写波浪线这类延迟绘制的层同样会透出来（Search Everywhere 也是）。弹窗应该在它们上面。

## 进度
