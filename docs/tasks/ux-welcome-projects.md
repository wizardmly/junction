---
id: ux-welcome-projects
title: 欢迎页按 AS 的 Projects 页排，加 Search projects
features: [项目组件]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-welcome-projects
pr: 414
claimed: 2026-12-07
files: [src/ui/workspace/chrome.rs, src/ui/workspace/mod.rs]
---

## 要做什么

AS 欢迎窗口的 Projects 页：上面一行是 “Search projects” 搜索框和 New Project / Open / Get from VCS 按钮，下面是最近项目列表。这里的欢迎页是居中的大标题、一排按钮、窄窄的 “Recent Projects” 列表，没有搜索。

## 进度

- 2026-12-07：`Workspace` 加 `welcome_search`（“Search projects”，改动时重绘）。`render_welcome` 在有最近项目时改成 640 宽、靠上的一栏：标题、搜索框 + Open / Get from VCS / New Repository、列表（按名字和路径过滤，项目图标颜色按它在完整列表里的位置，过滤后不变；搜不到显示 “No projects found”；列表可滚动）。没有最近项目时保持原来居中的样子（AS 也是）。出错提示两种布局共用。Linux 实测：两个最近项目，输入 “now” 只剩 nowinandroid，再输入别的显示 No projects found。没做：AS 欢迎窗口左边的 Projects / Customize / Plugins / Learn 栏和单独的欢迎窗口；New Project（这里没有新建工程向导）。
