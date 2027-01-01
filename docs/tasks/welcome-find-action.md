---
id: welcome-find-action
title: 欢迎页的 Find Action（Ctrl+Shift+A）
features: Find Action
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/welcome-find-action
pr: 929
claimed: 2027-01-01
files: src/ui/workspace/search.rs, src/ui/search_everywhere.rs, src/ui/workspace/chrome.rs
---

## 要做什么

Android Studio 的欢迎页按 Ctrl+Shift+A 能搜命令（New Project、Open、Get from VCS、Settings…）。Junction 在没打开工程时
按了没反应。

## 进度

- 2027-01-01：做完。欢迎页 `open_search_everywhere(Actions)` 打开只有 Actions 页签的弹窗（`SearchEverywhere::actions_only`），
  条目按 `WELCOME_ACTIONS` 过滤。Xvfb 实测打开 Settings。只测了 Linux。
