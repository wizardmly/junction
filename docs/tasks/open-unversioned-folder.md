---
id: open-unversioned-folder
title: 打开不是 Git 仓库的文件夹
features: 项目
status: claimed
owner: "Claude（项目线程）/ 替 Megan 干活"
branch: task/open-unversioned-folder
pr:
claimed: 2026-12-27
files: [src/model.rs, src/git/command.rs, src/ui/workspace/chrome.rs]
---

## 要做什么

现在打开一个不是 Git 仓库（下面也没有仓库）的文件夹，欢迎页只报 “Cannot open the folder”。Android Studio 什么文件夹都能打开：没有版本控制时分支处显示 “Version control”，可以从那里启用 Git。

## 进度
