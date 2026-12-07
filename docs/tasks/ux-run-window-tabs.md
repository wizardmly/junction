---
id: ux-run-window-tabs
title: Run 窗口的内容标签和其他工具窗口统一
features: [Run 工具窗口标签页]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-run-window-tabs
pr: 409
claimed: 2026-12-07
files: [src/ui/run_views.rs]
---

## 要做什么

跑过测试后 Run 窗口顶部有 “app” 和测试两个标签。新 UI 里这是工具窗口标题栏的内容标签：前面是窗口名 “Run”，选中的标签是圆角高亮（和 Build、Problems、Terminal 一样）。这里没有 “Run” 标题，标签是编辑器那样的蓝色下划线；切到 app 标签时，标签栏和下面 app 的标题行各有一个 Hide 按钮。

## 进度

- 2026-12-07：`RunView::render_tabs` 的标签栏前面加 “Run” 标题，标签改成 `BuildView` 的样式（高 24、圆角 4、选中 `palette.selection` 背景、悬停 `palette.hover`）；有标签栏时 app 标题行不再放 Hide。Linux 实测：nowinandroid 里 Ctrl+Shift+F10 跑 `UserNewsResourceTest`，Run 窗口标题栏是 “Run” + 高亮的测试标签。Debug 窗口的 Threads & Variables / Console 是 runner 标签，AS 里本来就是下划线，没改。
