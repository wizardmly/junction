---
id: ux-welcome-chrome
title: 没打开项目时只显示欢迎页（不带工具窗口栏和项目按钮）
features: [项目组件]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-welcome-chrome
pr: 918
claimed: 2027-01-01
files: src/ui/workspace/mod.rs, src/ui/workspace/chrome.rs
---

## 要做什么

AS 的欢迎窗口没有工具窗口栏、状态栏和项目 / 分支 / 运行按钮。这里没打开项目时两侧的工具窗口按钮、“No Project”、“No branch”、Update / Commit / Push 都还在，点了也没东西。

## 进度

- 2027-01-01：做完。`Workspace::render` 在没有项目时只画标题栏、`render_welcome` 和弹层；`render_title_bar` 里项目组件、分支组件、VCS 按钮和 Search Everywhere 只在有项目时画。Linux 实测：空欢迎页、新建项目后工具窗口回来、Close Project 回到带最近项目的欢迎页、Settings 能打开。
  - 原有限制（没改）：没打开项目时 Search Everywhere / Find Action 不可用（`open_search_everywhere` 直接返回），AS 欢迎窗口可以用 Find Action。
