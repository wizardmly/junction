---
id: reload-external-changes
title: IDE 在前台时，别的程序改了打开的文件也能马上重载
features: 设置 › Sync external changes
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/reload-external-changes
pr:
claimed: 2027-01-01
files: src/infra/disk_state.rs, src/ui/workspace/disk_watch.rs, src/ui/file_editor.rs, src/ui/project_view.rs
---

## 要做什么

现在只在窗口重新激活、离开内置终端时重新读盘（另有可选的空闲时定期同步）。窗口一直在前台时（AI agent 在后台改
代码、Gradle 任务生成或格式化源码），编辑器里一直是旧内容。IntelliJ 靠文件监视器（`SaveAndSyncHandlerImpl` 的
scoped VFS refresh，受 “Sync external changes” 开关控制）随时带进来。这里不加依赖：每秒看一下打开的文件和项目视图里
展开的目录的修改时间 / 大小，有变化就重载。

## 进度
