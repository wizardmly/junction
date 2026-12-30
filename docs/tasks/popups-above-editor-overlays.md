---
id: popups-above-editor-overlays
title: 吸顶行和行号栏图标盖在“在文件中查找”等弹窗上面
features: [M8]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/popups-above-editor-overlays
pr: 891
claimed: 2026-12-30
files: [src/ui/workspace/search.rs, src/ui/find_bar.rs, src/ui/common.rs]
---

## 要做什么

编辑器往下滚出现吸顶行时按 Ctrl+Shift+F，吸顶行画在弹窗上面，挡住搜索框。行号栏图标、拼写波浪线这类延迟绘制的层同样会透出来（Search Everywhere 也是）。弹窗应该在它们上面。

## 进度

- 2026-12-30：原因是编辑器的吸顶行、图标等用 `deferred` 延后绘制，`render_popups` 里的弹窗是普通 `div`，永远画在它们下面。现在整组弹窗（含点击关闭的底层）包进 `deferred`，优先级 `common::POPUP_LAYER`（5，对话框 10 起、菜单 100）；搜索历史列表跟着提到 `POPUP_LAYER + 1`。
- 坑：以后编辑器里新加的 `deferred` 层优先级要小于 5。
- Linux Xvfb 实测：吸顶时开 Find in Files / Search Everywhere、历史列表、点结果行、点外面关闭。Windows 未实测。
