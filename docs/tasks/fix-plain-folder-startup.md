---
id: fix-plain-folder-startup
title: 启动时直接打开非 Git 文件夹，项目树为空
features: 打开不是 Git 仓库的文件夹
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/fix-plain-folder-startup
pr: 950
claimed: 2027-01-02
files: src/model.rs, docs/FEATURES.md
---

## 要做什么

启动时（命令行参数或恢复上次项目）打开不在 Git 里的文件夹，项目树只有一个空的根节点，索引、Go to File 都是空的。原因：`RepoModel::new` 里同步走 `reload_unversioned`，`RepoEvent::Reloaded` 在 Workspace 订阅之前就发掉了。

## 进度

- 2027-01-02：`model.rs` 的 `reload_unversioned` 把 `RepoEvent::Reloaded` / `LogLoaded` 放到下一轮事件里发。Linux Xvfb 实测命令行打开非 Git 文件夹：项目树和索引正常；9449 个文件的 IntelliJ 源码目录约 5 秒索引完。单测 1672 通过（没有 GUI 级测试框架，没加单测）。
